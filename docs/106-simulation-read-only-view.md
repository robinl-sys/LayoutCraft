# 106. Simulation read-only view and missing-data highlights (SIM-41 first slice)

Status: first SIM-41 slice built 2026-12-25 in the simulation loop: a read-only simulation view that frames shapes and connectors with
missing or invalid data on the drawing, backed by `SimulationRun::error_shapes`. App UI in
`rust/layoutcraft-app/src/simulation_ui.rs` and `main.rs`; engine helper in `rust/layoutcraft-engine/src/simulation.rs`; en/de/es
labels. No new MCP tool (tool count stays **143**). This is LayoutCraft's own product definition, not BPMN execution semantics or a
conformance claim. SIM-41 was then completed by the live progress/Stop slice ([115](115-simulation-live-progress.md)) and the maintainer's option 1 decision (2026-12-25); token-movement canvas animation is optional and not built.

## What is built

- **Engine helper (`SimulationRun::error_shapes`):** returns the shapes or connectors named by error findings in finding order, each listed
  once: what a host can frame on the drawing in a read-only view. Notes, errors without a shape (for example a page with no BPMN process or
  Level 3 without any resource definitions) and duplicate shapes are left out.
- **Read-only note in Process > Simulate:** the window says `Read-only results: nothing in this window changes the drawing.` under the level
  strip. The window already never changes the drawing; this makes that visible in the result workspace.
- **Highlight problems on the diagram:** a checkbox in the Process > Simulate window (default on, enabled when the last run has error findings
  with a shape) frames every shape or connector from `error_shapes()` on the canvas in the red `SIMULATION_PROBLEM` outline with a `Problem`
  tag. The frames and tags are drawn only while the Simulate window is open, the checkbox is on and the run is for the shown page; they are
  gone when the checkbox is unchecked, the window closes, or the page changes. Shapes and connectors are framed the same way the Review
  window marks changed shapes, and an error finding's existing **Select shape** link still selects the shape. Nothing is written to the
  drawing; no undo step is added.
- **Locales:** three new labels in English, German and Spanish (`simulate.read_only`, `simulate.highlight_problems`, `simulate.diagram_problem`;
  2629 keys each).

## Tests

- `cargo test -p layoutcraft-engine --lib`: 122 tests pass, including the new
  `simulation::tests::error_shapes_lists_each_error_shape_once_and_skips_notes_and_global_errors` (a note shape, a global error and a
  duplicate error shape are handled; `shape_a` and `connector_c` are kept in order).
- `cargo test -p layoutcraft-engine --test simulation`: 18 tests pass; `missing_data_is_reported_with_the_shape_it_is_about` now also
  checks that a missing trigger count names the start shape and a missing duration names the task shape in `error_shapes()`.
- `cargo test -p layoutcraft-app`: the extended frame test
  `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` checks the read-only line, the red
  `SIMULATION_PROBLEM` frame and the `Problem` tag for the start shape with a missing trigger count, and that unchecking
  **Highlight problems on the diagram** removes both. The full app suite passes 447 + 1 + 5 tests.
- `cargo test -p layoutcraft-sim` (89), `cargo test -p layoutcraft-mcp` (53), wasm check, `cargo xtask provenance` (1271 files),
  `cargo xtask notices --check`, locale parity (2629 keys) and `git diff --check` pass.

## Limits and what remains

- The canvas is still editable while the Simulate window and its highlights are shown; the read-only view means its results and frames never
  change the drawing, not that editing is locked. A dedicated locked simulation mode is not built.
- Only error findings with a shape are framed; notes and global errors (no BPMN process, no resource definitions) are shown in the window
  only. The overlay shows on the current page.
- The animated live run with Start/Stop was added in the next slice ([115](115-simulation-live-progress.md)) without token movement; the window's
  synchronous path stays the fast path; token-movement canvas animation is optional and not built (SIM-41 complete by maintainer decision
  2026-12-25).
- Not tried by hand in a release build and not compared with Bizagi Modeler.
