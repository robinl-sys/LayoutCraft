# LayoutCraft — handover documentation

Last updated: 2026-10-28

This folder documents the current state of LayoutCraft from the VSDX import,
round-trip save, authored-object save, fresh-package and feature-sprint work. It
is intended to be read before changing the importer or writer.

## Using and building

- [48 Features and file formats](48-features.md)
- [49 Building and testing](49-building.md)
- [32 AI assistant (MCP server)](32-mcp.md)
- [50 Code signing policy (draft, not in effect)](50-code-signing-policy.md)
- [51 Libraries from craft-libs (adopted and todo)](51-craft-libs.md)

## Start here

1. [Overview and status](01-overview.md)
2. [Running on Windows](02-windows-setup.md)
3. [Architecture](03-architecture.md)
4. [Visio import](04-visio-import.md)
5. [VSDX save](05-vsdx-save.md)
6. [Testing and Visio validation](06-testing.md)
7. [Known gaps and next steps](07-known-gaps.md)
9. [File reference](09-file-reference.md)
12. [Handover brief for a Linux/Rust port](12-handover-rust.md)
13. [Document schema and golden fixtures](13-document-schema.md)
14. [v1 scope and provenance](14-v1-scope-provenance.md)
15. [Native conformance runner](15-conformance-runner.md)
17. [v1 desktop UI toolkit](17-ui-toolkit.md)
18. [Rust core: model and VSDX package](18-rust-core.md)
19. [Headless scene/SVG/raster renderer](19-headless-renderer.md)
20. [VSDX patch writer](20-vsdx-patch-writer.md)
21. [Fresh VSDX writer](21-fresh-writer.md)
42. [Removal of the JavaScript editor](42-javascript-removal.md) (what went, what stays, how to run the tools now)
44. [Document model: in-memory source of truth, undo journal, recalculation, save (design)](44-document-model.md)
47. [Old Visio formats: `.vsd` and `.vdx`](47-legacy-formats.md)

## Test fixtures and distribution

- [Provenance statement](../PROVENANCE.md) — what the project claims, and what it does not
- [38 Private test fixtures](38-private-fixtures.md)
- [39 Public fixture replacement](39-fixture-replacement.md) — the redistributable
  self-authored set in `fixtures/public/`
- [41 Legal-risk audit loop](41-legal-audit-loop.md) — the repeatable audit prompt
  and the residual owner/counsel questions
- [43 UI parity with Visio](43-ui-parity.md) — layout and convention comparison, ribbon table, keys,
  roadmap and naming proposals (planning document)
- [45 Containers](45-containers.md) — what was measured about containers and their membership
- [52 Desktop parity: what is left](52-desktop-todo.md) — the working list for the desktop app, the gaps in both hosts, and the same feature in each host
- [53 Package check (read-only)](53-package-check.md) — what `validate_package` checks, and what it found on the local corpus
- [54 My Shapes folder and empty stencils](54-my-shapes.md) — measured in Visio, and what the menu does
- [55 Open and Repair](55-open-and-repair.md) — what is repaired on a copy, and the Visio measurements behind it
- [56 How the window looks](56-interface-look.md) — interface colours and shape cards of the desktop app
- [56 Text on a line](56-line-labels.md) — measured in Visio: margins that leave no height
- [57 Writing stencils](57-stencil-writing.md) — a new stencil, shapes added as masters, what Visio needs in the file
- [58 SVG pictures](58-svg-pictures.md) — an SVG file as a picture: what is written, what is left out
- [59 SVG as editable shapes](59-svg-shapes.md) — one shape for each path; what is left out; the draw.io and Excalidraw exports
- [60 Managing stencils](60-stencil-management.md) — rename, delete, duplicate, reorder; what Visio records
- [61 Editing a master](61-stencil-master-editing.md) — a master as a one-page drawing; placed shapes stay
- [62 Stencils that are ours to ship](62-open-stencils.md) — own SVG sources, builder, and where more material may come from
- [62 Picking and ungrouping](62-picking-and-ungrouping.md) — a click picks what is painted; a picked part stands for its group
- [63 Nested masters](63-nested-masters.md) — where a shape takes its cells from, `master_id` against `master_explicit`, groups with a body, frames that are not ink
- [64 DWG reader, stage 1](64-dwg-reader.md) — the R13/R14 DWG container: file header, section checks, object map (nothing is drawn yet)
- [65 Document parity](65-document-parity.md) — drawings that look as in Visio: what is measured, how, and what is not (features are in 43 and 52)
- [66 Connector rerouting](66-connector-reroute.md) — what Visio's reroute settings do (measured), and a way to keep a user's route: automatic or pinned
- [67 Keyboard shortcuts](67-keyboard-shortcuts.md) — the desktop keys by group, how plain letters are treated, and the plan for changing keys
- [68 Release checklist](68-release-checklist.md) — collecting highlights, release notes, updating the front page, version and checks
- [75 ArtCraft practices](75-artcraft-practices.md) â what LayoutCraft adopted from ArtCraft, what was left out, and `cargo xtask artcraft` with its weekly check
- [76 Regression write-ups](76-regressions.md) â one dated note per non-obvious regression, with the check that would catch it; first entry: obstacle avoidance off by default
- [77 BPMN MIWG reference results](77-bpmn-miwg.md) - pass, partial and fail for the reference files drawn, rendered and written back (`cargo xtask bpmn-miwg`)
- [78 Translatable engine messages](78-translatable-engine-messages.md) - how the engine's errors and notes are shown in German and Spanish
- [79 Process simulation: scope and decisions](79-simulation.md) - the `layoutcraft-sim` crate (Level 1 validation, Level 2 time analysis), the engine glue on the drawn page, the Process > Simulate window, the MCP `simulate_page` tool, Shape Data rows, probability and timing rules, supported constructs and wording
- [80 BPMN documentation and typed extended attributes](80-bpmn-documentation.md) - Process > Documentation: process and element documentation with a safe rich-text subset, typed extended attributes shared across element types, storage in the drawing and `.bpmn`, attribute XML exchange, Bizagi mapping, MCP tools and exports
- [81 BPMN implementation loop](81-bpmn-loop.md) - the working queue and rules for the in-scope BPMN items that can be built, tested offline and documented one loop at a time
- [82 BPMN properties, transforms and flow markers](82-bpmn-properties.md) - Process > BPMN Properties, dedicated `BPMN_*` fields and pickers, BPMN-aware transform commands and the default/conditional sequence-flow markers (BP-77)
- [83 BPMN connection rules and message-flow checks](83-bpmn-connections.md) - shared connection legality table, Check Process rules for message-flow endpoints, pools, event-based gateways and boundary hosts, and legal-target advice while drawing (BP-78)
- [84 BPMN performers and resources](84-bpmn-performers.md) - Role/Entity performer definitions, process and activity assignments, `.bpmn` resource roles, documentation columns and default simulation resources (BP-79)
- [85 BPMN multi-page export, data inputs/outputs and event associations](85-bpmn-multipage.md) - per-page export keeping other pages' elements in the model, data input/output drawing, event data associations, reference ids (BP-82)
- [86 Model-wide BPMN documentation](86-bpmn-model-docs.md) - model-wide interactive HTML, Word, PDF, CSV and Excel documentation with page selection/order, styles, element selection, wizard, batch CLI and style files (BP-60/BP-80)
- [87 Plain XPDL 2.2 import (read-only)](87-xpdl.md) - plain `.xpdl` files read into the BPMN model (BP-62 slice): content detection, mapping, inline attributes, attachment privacy, reported unsupported parts and limits
- [88 Comment categories](88-comment-categories.md) - user-defined comment categories, tagging, filtering in the Comments pane, and the MCP `comment_categories` tool (BP-83 slice)
- [89 XPDL 2.2 export](89-xpdl-export.md) - writing one page as a plain XPDL 2.2 Package (pools, lanes, processes, activities, events, gateways, transitions, message flows, data, artifacts, graphics), what is noted as not carried, and limits (BP-62 writer slice)
- [90 On-premise collaboration design](90-on-prem-collaboration-design.md) - design only for BP-83 remainder: shared bundle, per-page locks/leases, local profiles, sync/conflict plan, phases and tests to approve before code
- [91 Visio BPMN-stencil mapping](91-visio-bpmn-mapping.md) - mapping measured Visio BPMN-stencil Shape Data to LayoutCraft BPMN masters and `BPMN_*` rows in one undo step, automatic on open in the app and MCP, unmapped/invalid reporting, limits (BP-61 slice)
- [92 Simulation inclusive gateway and event delays](92-simulation-inclusive-gateway.md) - SIM-23 first slice: inclusive gateway activation probabilities and activation-group joins, optional intermediate-event `SIM_Duration` delays, nested split refusal and limits
- [93 Simulation event-based gateway and timer boundary](93-simulation-event-gateway-boundary.md) - SIM-23 second slice: exclusive event-based gateways with catching-event targets, timer boundary events on timed activities at Level 2, refusals, tests and limits
- [94 Simulation event sub-process and standard loop](94-simulation-event-subprocess-loop.md) - SIM-23 third and final slice: top-level timer event sub-processes, `SIM_LoopCount` standard loops, cancellation/late-timer rules, refusals, tests and limits
- [95 Simulation message, signal and link matching](95-simulation-message-signal-link.md) - SIM-24: all page processes simulated together, message flows counted, message/signal/link intermediate event matching by flow or key, missing-pair validation, tests and limits
- [96 Simulation resources and queueing](96-simulation-resources.md) - SIM-30 first slice (Level 3): resources from Performers, one resource per timed activity, FIFO queueing, activity waiting and per-resource busy/idle/utilisation/wait results, interruptions, app/MCP level, tests and limits
- [97 Simulation resource counts and cost](97-simulation-resource-costs.md) - SIM-30 second slice (Level 3): configurable resource count/fixed/hourly cost, activity fixed cost, per-resource and run cost totals, UI/CSV/MCP, tests and limits
- [98 Simulation multiple resource requirements](98-simulation-resource-requirements.md) - SIM-30 third slice (Level 3): multiple resources per activity, AND/OR requirement groups with backtracking, quantities, all-or-nothing shared FIFO queueing, `SIM_Resource` `;`/`|`/`xN` syntax, tests and limits
- [99 Simulation statistics, total waiting, bottleneck ranking and resource tabs](99-simulation-statistics-bottlenecks.md) - SIM-30 fourth slice (SIM-30 complete): population standard deviation, run total waiting, bottleneck ranking, served activities, per-resource result tabs, CSV/JSON/UI, tests and limits
- [100 Simulation resource calendars](100-simulation-calendars.md) - SIM-31 first slice (Level 4): weekly availability calendar text on performer definitions, 24/7 default, queueing/work across closed periods, available time/calendar results, engine/app/MCP level `calendars`, tests and limits
- [101 Simulation calendar start date, recurrence and holidays](101-simulation-calendar-recurrence.md) - SIM-31 second slice (Level 4): `SIM_StartDate`, Daily/Monthly/Yearly calendar clauses, whole-day holidays, date-anchored Level 4 schedule arithmetic, tests and limits
- [102 Simulation named calendar definitions and default calendar](102-simulation-calendar-definitions.md) - SIM-31 third slice (Level 4): named model calendar definitions and default calendar fallback, performer calendar resolution, engine CRUD, four MCP tools (139 tools), tests and limits
- [103 Simulation calendar editor window](103-calendar-editor-window.md) - SIM-31 fourth slice (SIM-31 complete): Process > Calendars window with definitions list/form, default checkbox, delete/new, resource availability matrix, one-step Save assignments, engine batch assignment methods, tests and limits
- [104 Simulation named scenarios, Shape Data overrides and replications](104-simulation-scenarios-replications.md) - SIM-40 first slice: named model scenarios with level/seed/replications and per-element Shape Data overrides, duplicate/delete, scenario and replicated runs with aggregate statistics, four MCP scenario tools (143 tools) and `simulate_page` scenario/replications envelope, tests and limits
- [105 What-If Comparison window and scenario tabs](105-what-if-comparison-window.md) - SIM-40 second slice (SIM-40 complete): Process > Simulate scenario tabs, New/Duplicate/Delete scenario and override editor, engine `compare_scenarios` with changed-cell flags, What-If Comparison window with sides line and red changed rows, tests and limits
- [106 Read-only simulation view and missing-data highlights](106-simulation-read-only-view.md) - SIM-41 first slice: engine `SimulationRun::error_shapes()`, Process > Simulate read-only note and Highlight problems on the diagram checkbox, red frames and Problem tags on error shapes, tests and limits
- [107 Simulation results Excel export and pre-run check](107-simulation-export-precheck.md) - SIM-44: engine `SimulationRun::to_csv`/`to_xlsx` with one sheet per result table, Export Excel... in Process > Simulate, pre-run Check Process gate with Run anyway, tests and limits
- [108 BPSim 1.0/2.0 XML and .bpm BPSimData import](108-simulation-bpsim.md) - SIM-42 first slice: engine `bpsim.rs` parser/writer subset, `Engine::export_bpsim`, notes for unmapped items, `.bpm` non-empty BPSim parts mapped to Shape Data, attribution, tests and limits
- [109 BPSim scenario properties and named scenarios](109-simulation-bpsim-scenarios.md) - SIM-42 second slice: `BpsimScenario` seed/replications, one exported Scenario per named `ScenarioDef` with effective rows, `.bpm` single/multiple BPSim scenario mapping to named scenarios, tests and limits
- [110 BPSim export in the app and MCP](110-simulation-bpsim-export-app-mcp.md) - SIM-42 third slice: Export pane BPSim 1.0/2.0 `.bpsim` formats, MCP `export` `bpsim1`/`bpsim2`, oracle update, tests and limits
- [111 Standalone BPSim import into an open drawing](111-simulation-bpsim-standalone-import.md) - SIM-42 fourth slice: `Engine::import_bpsim_xml(page, bytes)` rows/scenarios in one undo step, JSON summary, tests and limits
- [112 Standalone BPSim import in the app and MCP](112-simulation-bpsim-import-app-mcp.md) - SIM-42 fifth slice: Process > Simulate Import BPSim... button, MCP `import_bpsim` tool (144 tools), locales, tests and limits
- [113 BPSim performer resource settings](113-simulation-bpsim-resource-settings.md) - SIM-42 sixth slice: `BpsimResource` Quantity/FixedCost/UnitCost to performer capacity/costs, create/update performers on import, tests and limits
- [114 BPSim Scenario calendars and SIM-42 complete](114-simulation-bpsim-calendars.md) - SIM-42 seventh slice (SIM-42 complete): named calendars as Scenario Calendar iCalendar elements with X-LAYOUTCRAFT-AVAILABILITY, parser/import create or update calendars, tests and limits
- [115 Simulation live progress with Stop/cancel](115-simulation-live-progress.md) - SIM-41 second slice: `SimulationProgress`/`Error::Cancelled` control callbacks, engine with_control methods, Process > Simulate Start live run worker with progress line and Stop, locales, tests and limits
- [Feature names](feature-names.md) — naming checks and the labels to ship (naming policy record, not legal advice)

## Quick start

Prerequisites: a current stable Rust toolchain (`rustup`); for the browser shell also the `wasm32-unknown-unknown` target and a current Chrome or Edge;
Microsoft Visio 2021/365 only for the compatibility checks. No Node.js is needed.

```sh
cd rust
cargo run --release -p layoutcraft-app        # the desktop app
cargo xtask serve                             # the browser build: http://127.0.0.1:8137/web-host/index.html
```

The browser build needs `web-host/layoutcraft-app_bg.wasm` and `web-host/layoutcraft-app.js`, which are not committed: build them once with `CARGO_TOOLCHAIN= sh tools/build-web-host.sh public` (from the repository root, with the `wasm-bindgen` tool installed, see [49](49-building.md);
leave `CARGO_TOOLCHAIN=` out on the maintainers' Windows machine, which pins the GNU toolchain). `cargo xtask serve [port] [--host <address>]` is a small static file
server for the repository root on 127.0.0.1 (see [42](42-javascript-removal.md)); `cargo xtask provenance`, `cargo xtask notices [--check]`, `cargo xtask craft-libs` and `cargo xtask artcraft` are the other repository tools.

## What is currently true

- The editor is the Rust core (`rust/`) behind two hosts: the native egui desktop app and the same app compiled to WebAssembly for the browser (`web-host/`, [71](71-browser-host.md)).
  This list is a handover summary; the JavaScript editor it was partly written for has been removed ([42](42-javascript-removal.md)).
  [48](48-features.md) describes the features as they are now.
- `.vsdx`, `.vstx`, `.vsdm` and `.vstm` files are imported by reading the OPC
  package directly in the Rust core. `.vsd` (versions 5, 6 and 11) and `.vdx` are
  converted to a `.vsdx` package first ([47](47-legacy-formats.md)).
- Opening a VSDX retains the original package. Saving can **patch** that
  package, preserving unknown parts, masters, images and macros.
- New shapes, connectors and pages created in LayoutCraft are written as inline
  Geometry objects without a stencil.
- Page-level Visio groups import with membership metadata and select/move as a
  unit; `Ctrl+G`/`Ctrl+Shift+G` group editor objects. Containers/lists import
  their real `Relationships` membership and selection is container-aware.
  Rotated groups import with the composed transform and save a whole-group
  move; horizontal/vertical swimlanes and CFFs import and render (the built-in
  Cross-functional template draws its lanes as plain shapes; there is no lane
  editing in the app yet). Rich text/fields, Shape Data, autosize and
  hyperlinks import/edit/save, connector route style/fixed/walk/line-jump
  config is editable, and themes/quick styles plus document default colours
  are applied. A layered auto-layout re-arranges the selection or page
  top-down/left-to-right (locked shapes, shapes inside groups and connectors
  stay), and the labelled Connect tool creates arrow connectors by clicking a
  source and target. Pictures import/render/crop/adjust/save, and can be
  inserted, replaced or dropped in. A callout attached to a shape follows it
  and its tail is updated (callouts and lists are made through the MCP server);
  LayoutCraft-authored data bars and icon sets are not built yet (data graphics
  made by Visio import and draw). Rotated resize and
- If no original package is available, or the document was created from JSON,
  a **complete new VSDX package** is generated.
- Deleting a page while patching offers to rebuild a fresh package with the
  page omitted.
- All nine files in `examples/` have been rebuilt from scratch, re-imported,
  ZIP-checked and opened in LibreOffice. They and the patched/fresh/added-page
  outputs have now also been opened in Microsoft Visio LTSC Professional 2021
  without repair dialogs; see [Testing](06-testing.md) for the matrix and the
  connector-glue defect that run found and fixed.
- This document was first written for a working copy that was not yet a Git
  repository; the history now lives in Git (and the old phase log was removed).

## Most important handover caveat

The writer is deliberately pragmatic rather than a full Visio object model.
It round-trips a lot of real-world content, but a fresh rebuild flattens:

- imported masters into inline Geometry
- per-part fills/strokes into one fill/line per shape
- rich text is no longer flattened: runs, paragraphs, fields, Shape Data and
  hyperlinks are modelled; canvas text-selection formatting and text-level
  hyperlink runs remain editor gaps
- pictures are no longer flattened: media parts, page relationships and
  Content-Types are written; EMF/WMF/TIFF are preserved but not previewed
- Shape Data and LayoutCraft-authored text callouts, headings, data bars, icon sets
  and colour-by-value rules are written; native DataGraphic masters and comments
  are not
- macros/custom properties, OLE/ink and content that never entered the editable
  model

Patching an existing package preserves all of that as package bytes, but it
still has a small set of unsupported edits documented in
[Known gaps](07-known-gaps.md).

Further notes (research, working logs, legal and release preparation) are kept in a private repository and are not part of this one.

## Recommended first actions on Windows

1. Read [Running on Windows](02-windows-setup.md) and start the app or the server.
2. Open each file in `examples/` and compare against its PNG thumbnail where
   one exists.
3. Save a patched copy of **MS Example.vsdx**, open it in Visio and confirm
   Visio does not show a repair dialog.
4. Save a fresh copy of a new/blank document and of **MS Example.vsdx**
   imported as JSON, then open both in Visio.
5. Work through the checklist in [Testing](06-testing.md).
6. Record every Visio repair prompt or visual mismatch in
   [Known gaps](07-known-gaps.md) before changing code.
- [69 Accessibility review](69-accessibility-review.md) — what was checked in the desktop app, the control-name test, the gaps filed
- [70 Draft notes for the next release](70-release-draft-next.md) � notes written from the changelog, known limits, what was and was not checked, checklist status (not published)
- [71 The Rust browser host](71-browser-host.md) — replacing the JavaScript shell with the egui app on wasm: stages, constraints, risks
- [72 BPMN 2.0](72-bpmn.md) - scope, decisions and evidence of the BPMN file layer; the wording "based on BPMN 2.0"
- [73 BPMN 2.0 coverage](73-bpmn-coverage.md) - which elements are typed, kept as written, drawn or validated
- [74 Bizagi .bpm import](74-bizagi-bpm.md) - read-only import of Bizagi Process Modeler `.bpm` files into the BPMN drawing model
- [80 BPMN documentation and typed extended attributes](80-bpmn-documentation.md) - documentation and attribute authoring, storage and interchange (BP-75 and BP-76)
- [81 BPMN implementation loop](81-bpmn-loop.md) - queue and rules for the loopable BPMN items
- [82 BPMN properties, transforms and flow markers](82-bpmn-properties.md) - properties, transforms and markers (BP-77)
- [83 BPMN connection rules and message-flow checks](83-bpmn-connections.md) - connection rules, checks and drawing advice (BP-78)
- [84 BPMN performers and resources](84-bpmn-performers.md) - performers, resources and assignment model (BP-79)
- [85 BPMN multi-page export, data inputs/outputs and event associations](85-bpmn-multipage.md) - multi-page export and data/event drawing (BP-82)
- [86 Model-wide BPMN documentation](86-bpmn-model-docs.md) - model-wide HTML/Word/CSV/Excel documentation (BP-60/BP-80 first slice)
