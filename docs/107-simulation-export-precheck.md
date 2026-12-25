# 107. Simulation results Excel export and pre-run check (SIM-44)

Status: SIM-44 built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): simulation results now export
to an `.xlsx` workbook in the engine as well as CSV, and Process > Simulate runs Check Process first and blocks a run while Check
Process reports errors unless **Run anyway** is ticked. Engine in `rust/layoutcraft-engine/src/simulation.rs`; app in
`rust/layoutcraft-app/src/simulation_ui.rs` and `main.rs`; en/de/es labels. No new MCP tool (tool count stays **143**). This is
LayoutCraft's own product definition, not BPMN execution semantics or a conformance claim. **SIM-44 is complete** with the documented
limits below.

## What is built

- **Engine CSV and Excel export (`SimulationRun::to_csv`, `SimulationRun::to_xlsx`):** the CSV generation that lived in the app moved into
  the engine unchanged (`to_csv(page_name, scenario)` returns the same CRLF text, `None` when the run has no results). `to_xlsx` writes an
  `.xlsx` package with one worksheet per result table, using the same columns and values as the CSV:
  **Summary** (page, scenario, level, seed, tokens and time summary), **Activities** (tokens, wait/service/throughput statistics on Levels
  2-4), **Resources** and **Costs** on Levels 3-4, **Sequence flows**, **End events**, **Unfinished tokens** when there are stuck tokens,
  and **Notes** when there are notes. Cells are inline text only, so nothing in the workbook is a formula; a run without results returns an
  `Err`. The workbook reads back with `workbook_csv` / `Engine::table_text_from_workbook` by sheet name.
- **Export Excel in Process > Simulate:** the window adds **Export Excel...** next to Export CSV..., enabled when the last run has results.
  It writes `simulation.xlsx` through the save dialog with an `Excel workbooks` filter (in the browser it downloads the name) and reports
  the saved path in the status line; an export error is shown in the status line. Neither export changes the drawing or adds an undo step.
- **Pre-run check:** when the window refreshes (opening, Run, changing level or scenario, changing page), it calls `Engine::check_bpmn` for
  the shown page and keeps its error-severity findings. When there are any, the window shows **Pre-run check (Check Process)**, the line
  `The process check found N error(s); the simulation did not run.`, each finding with its severity, rule, message and **Select shape**
  link, and a **Run anyway** checkbox; the simulation does not run until the box is ticked. Warnings and notes from Check Process do not
  block. Changing the page or scenario clears Run anyway so the gate applies again. Simulation findings (missing trigger count, durations,
  resources and so on) still appear exactly as before once a run happens.
- **Locales:** five new labels in English, German and Spanish (`simulate.save_xlsx`, `simulate.precheck_heading`,
  `simulate.precheck_blocked`, `simulate.run_anyway`, `filetype.Excel workbooks`; 2634 keys each).

## Tests

- `cargo test -p layoutcraft-engine --test simulation`: 19 tests pass, including the new
  `simulation_results_export_as_csv_and_excel_workbook`: a run without results has no CSV and an `Err` from `to_xlsx`; a Level 3 run with
  a Doctor performer, costs and an unused `SIM_StartDate` note exports CSV with the existing section headers, and the workbook reads back
  with the Summary, Activities, Resources, Costs, Sequence flows, End events and Notes sheets and their expected header rows (an unknown
  sheet name is an error).
- `cargo test -p layoutcraft-engine --lib`: 122 tests pass (unchanged).
- `cargo test -p layoutcraft-app`: the full suite passes **448 + 1 + 5** tests. The extended
  `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` checks the **Export Excel...** button and that
  `simulate.xlsx("Page-1")` starts with `PK`; the new `process_simulate_precheck_blocks_invalid_diagram_until_run_anyway` loads
  `fixtures/public/bpmn/check-problems.bpmn`, sees no simulation run, the blocked line and the first Check Process error, no Excel export
  without a run, then ticks **Run anyway** and checks a run exists and the undo depth did not change.
- `cargo test -p layoutcraft-sim` (89), `cargo test -p layoutcraft-mcp` (53), wasm check, `cargo xtask provenance` (1272 files),
  `cargo xtask notices --check`, locale parity (2634 keys) and `git diff --check` pass.

## Limits

- The workbook is not opened in Microsoft Excel or another spreadsheet program in tests; it is read back with the project's own workbook
  reader. Wide resource sheets do not wrap headers specially; cells are text, not typed numbers or formulas.
- Sheets are fixed-named; there is no user choice of sheets or columns, and the scenario name shown in the Summary sheet is the window's
  Scenario field (as in CSV).
- The pre-run gate uses Check Process errors only; simulation-specific missing data is reported by the simulation run after the gate. Run
  anyway is a per-window choice without a settings toggle.
- The animated live run with Start/Stop remains the next SIM-41 slice; BPSim import/export is SIM-42. Not tried by hand in a release build
  and not compared with Bizagi Modeler.
