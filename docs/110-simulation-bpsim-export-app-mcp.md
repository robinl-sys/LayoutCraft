# 110. BPSim export in the app and MCP (SIM-42 third slice)

Status: third SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): the existing
`Engine::export_bpsim` is now reachable from the desktop Export pane and from the MCP `export` tool as `bpsim1` and `bpsim2`. App in
`rust/layoutcraft-app/src/main.rs`, MCP in `rust/layoutcraft-mcp/src/lib.rs` and its oracle `tests/oracle/tools-list.json`; en/de/es
labels. The engine writer is unchanged from the first two slices ([108](108-simulation-bpsim.md),
[109](109-simulation-bpsim-scenarios.md)). This is LayoutCraft's own subset and product mapping, **not** a BPSim conformance claim;
no schema file is committed (attribution as in [108](108-simulation-bpsim.md)).

## What is built

- **Desktop Export pane:** File > Export lists two new formats at the end: **BPSim 1.0 (the current page's simulation parameters as a
  BPSim 1.0 XML file)** and **BPSim 2.0 (the current page's simulation parameters as a BPSim 2.0 XML file)**. Choosing one and
  Export... runs `Engine::export_bpsim` for the shown page and version, saves it as a `.bpsim` file through the save dialog (the
  suggested name is the drawing's stem with `.bpsim`) and shows `desktop_export`'s status line naming the version and any notes
  (for example that complex resources were not exported or that the page has no simulation parameters). The formats read the page's
  `SIM_*` Shape Data rows and named scenarios (one Scenario per named scenario, or the base scenario without named scenarios) and never
  change the drawing.
- **MCP `export` tool:** two new format values, `bpsim1` and `bpsim2` (the tool name and count stay at 143 tools). They return the
  BPSimData XML text, or write it below the root when `path` is given (the page is chosen with `page` as for the other formats). The
  tool's enum and description in the oracle list are updated, and an unknown format error message lists them. Export notes are not
  included in the MCP text result (the XML is returned as written); the app status line and the engine result carry them.
- **Locales:** five new labels in English, German and Spanish (`export.format_bpsim1`, `export.format_bpsim2`,
  `app.the_page_as_bpsim`, `filetype.BPSim 1.0 files`, `filetype.BPSim 2.0 files`; 2639 keys each).

## Tests

- `cargo test -p layoutcraft-app`: the full suite passes **449 + 1 + 5** tests. The new frame test
  `the_export_pane_offers_bpsim_xml` uses the built-in BPMN starter template, checks both format labels in the Export pane, runs
  `desktop_export` for `bpsim1` and `bpsim2`, checks the XML namespace (`http://www.bpsim.org/schemas/1.0` / `2.0`), `<BPSimData>`,
  the base scenario id and that the status line names the version and the no-simulation-parameters note.
- `cargo test -p layoutcraft-mcp --tests`: 53 tests pass (143 tools unchanged); `bpmn_files_are_drawn_and_written_below_the_root_only`
  now checks `bpsim1` and `bpsim2` text output, writing `out/sim.bpsim`, the namespace, and that a path above the root is refused.
- `cargo test -p layoutcraft-engine --test bpsim` (5), engine lib 122, engine simulation 19 + performers 3, layoutcraft-bpmn bizagi 11,
  engine `bizagi_import` 2, sim 89, wasm checks for sim and engine, `cargo xtask provenance` (1277 files), `cargo xtask notices --check`,
  locale parity (2639 keys each) and `git diff --check` pass.

## Limits and what remains

- BPSim export still writes only the subset of the first two slices: element parameters listed in [108](108-simulation-bpsim.md) and
  scenario id/name/description/seed/replication from named scenarios ([109](109-simulation-bpsim-scenarios.md)). Resource definitions
  from performer metadata (capacity, fixed/hourly costs), BPSim calendars, complex `SIM_Resource` requirements and
  `SIM_LoopCount`/`SIM_StartDate` export remain for the next slice.
- There is no app/MCP entry for standalone BPSim import and no BPSim embedded in a BPMN relationship (the engine API
  `Engine::import_bpsim_xml` is added in [111](111-simulation-bpsim-standalone-import.md)); `.bpm` import still maps BPSim parts and
  `.bpm` writing stays out of scope (maintainer decision). MCP returns the XML text without the export notes.
- The new `.bpsim` extension is LayoutCraft's choice for a standalone BPSimData file; Bizagi's own `.bpm` container is read-only and
  is not written. Nothing was checked against an XSD validator or Bizagi Modeler, and nothing was tried by hand in a release build.
