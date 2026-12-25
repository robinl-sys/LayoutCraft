# 112. Standalone BPSim import in the app and MCP (SIM-42 fifth slice)

Status: fifth SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): the existing
`Engine::import_bpsim_xml` is now reachable from Process > Simulate's **Import BPSim...** button and from the new MCP tool
`import_bpsim` (tool count **144**). App in `rust/layoutcraft-app/src/simulation_ui.rs` and `main.rs` (file dialog); MCP in
`rust/layoutcraft-mcp/src/lib.rs` and its oracle `tests/oracle/tools-list.json`; en/de/es labels. Attribution and provenance as in
[108](108-simulation-bpsim.md): schemas read from the CC BY 3.0 BusinessProcessSimulation/BPSim repository, no schema file committed,
no BPSim conformance claim.

## What is built

- **Process > Simulate: Import BPSim...** a new button beside Export Excel... reads a `.bpsim` file through the file dialog (on
  Linux/macOS the chooser also offers `.xml`), calls `Engine::import_bpsim_xml` for the shown page (rows, named scenarios and performer
  resource settings since [113](113-simulation-bpsim-resource-settings.md)) and refreshes the window. The window
  shows a status line from the JSON summary (`Imported BPSim 1.0 data: 2 row(s), 1 scenario(s) on page Page-1.`) or the engine error;
  the import is ONE undo step and the refresh shows the updated run, scenarios and findings. In the browser the file chooser reports
  that opening a BPSim file is not available there yet. `SimulationWindow::import_bpsim` keeps the logic testable without a dialog.
- **MCP tool `import_bpsim`:** takes `path` (a `.bpsim` or `.xml` file below the root), optional `page` (default 0) and
  `expectedRevision`; reads the file, calls `Engine::import_bpsim_xml` and returns the JSON summary `{page, pageName, version, rows,
  elements, scenarios, resources, calendars, notes}`. A wrong extension, a path outside the root, unreadable XML or a refused document is an error result
  that changes nothing. The tool is in the oracle list and the count test is updated to **144 tools**.
- **Locales:** five new labels in English, German and Spanish (`simulate.import_bpsim`, `simulate.imported`, `filetype.open_bpsim`,
  `filetype.BPSim files`, `app.opening_a_bpsim_file`; 2644 keys each).

## Tests

- `cargo test -p layoutcraft-app`: the full suite passes **449 + 1 + 5** tests; the extended frame test
  `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` checks the **Import BPSim...** button, calls
  `SimulationWindow::import_bpsim` with a BPSim 1.0 document on the loaded minimal page, checks the JSON summary rows/version, that
  the import is one undo step and that the window shows `Imported BPSim 1.0 data: 2 row(s), 1 scenario(s) on page minimal-no-diagram.`
- `cargo test -p layoutcraft-mcp --tests`: 54 tests pass (144 tools); the new `bpsim_import_tool_applies_rows_and_scenarios` imports
  the minimal page, writes a `.bpsim` file, calls `import_bpsim`, checks the summary (`version` BPSim 1.0, `rows` 2, elements
  `s`/`t`, scenario `Imported (scn_1)`), `simulate_page` level time gives 2 triggers and a 5-minute makespan and `get_bpmn_scenarios`
  shows the imported scenario with seed 3; it also checks refusal outside the root, a wrong extension and a missing file.
- Engine lib 122, engine BPSim 7, engine simulation 19 + performers 3, layoutcraft-bpmn bizagi 11, engine `bizagi_import` 2, sim 89,
  enginetext 3; wasm checks for sim and engine, `cargo xtask provenance` (1279 files), `cargo xtask notices --check`, locale parity
  (2644 keys each) and `git diff --check` pass.

## Limits and what remains

- The engine subset is unchanged from the earlier SIM-42 slices: resource definitions from performer metadata (capacity, fixed/hourly
  costs) and BPSim calendars (iCalendar) are not mapped; scenario author/version/Start/Duration/base currency stay unmapped and
  reported; complex `SIM_Resource` requirements and `SIM_LoopCount`/`SIM_StartDate` are not exported; BPSim embedded in a BPMN
  `relationship` extension is not read; `.bpm` writing stays out of scope (maintainer decision); multi-scenario standalone import keeps
  existing base rows (reported in the summary notes).
- The browser host cannot choose a BPSim file yet (the desktop dialog is used); the MCP tool reads below the server root only. Not
  checked against an XSD validator or Bizagi Modeler, and nothing was tried by hand in a release build.
- The animated live run with Start/Stop remains the other open SIM-41 item and still waits for design approval.
