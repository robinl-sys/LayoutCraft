# 115. Live progress with Stop/cancel (SIM-41 second slice, no token movement)

Status: second SIM-41 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389), by maintainer
decision after the first slice: a smaller slice with live progress and Stop/cancel for a running simulation, **without** token
movement or canvas animation. **SIM-41 was marked complete as built by the maintainer after this slice (option 1, 2026-12-25): canvas
token-movement animation is optional and not built.** Sim crate in `rust/layoutcraft-sim/src/lib.rs`,
`level1.rs`, `level2.rs`; engine in `rust/layoutcraft-engine/src/simulation.rs`; app in `rust/layoutcraft-app/src/simulation_ui.rs`
and `main.rs`; en/de/es labels. No new MCP tool (count stays 144) and no MCP progress/Stop. This is LayoutCraft's own design (not a
copy of another product's simulation screen) and not BPMN execution semantics or a conformance claim.

## What is built

- **Sim crate control callback:** `SimulationProgress { simulated_time (minutes), tokens_created, tokens_finished, events_processed }`
  and `Error::Cancelled` ("The simulation was stopped."). New `simulate_level1_processes_with_control`,
  `simulate_level2_processes_with_control`, `simulate_level3_processes_with_control` and
  `simulate_level4_processes_with_control` take `&mut dyn FnMut(SimulationProgress) -> bool`: the callback is called as tokens are
  created and processed (Level 1) or as arrivals and events are scheduled and processed (Levels 2 to 4); returning `false` stops the
  run with `Error::Cancelled` and no results. Existing functions keep their signatures and pass an always-continue callback; the
  crate stays pure without I/O, clock or threads.
- **Engine API:** `Engine::simulate_page_with_control(page, options, control)` and
  `Engine::simulate_page_scenario_with_control(page, scenario, options, control)` run the same reading/parsing and level dispatch as
  `simulate_page`/`simulate_page_scenario` with the callback; a cancelled run returns a `SimulationRun` with no results and an error
  finding `rule: "cancelled"`, and `SimulationRun::cancelled()` tells it apart from other errors. A callback that always returns
  true gives the same JSON as the ordinary run.
- **Process > Simulate — Start live run:** a new button starts the shown page (or selected scenario, with its level/seed/overrides)
  as a worker-thread run on a copy of the drawing package exported from the engine, so the UI keeps running and the drawing is not
  touched. While it runs the window shows a spinner, the progress line
  `Running... simulated time {time} min, {finished} of {created} tokens finished, {events} events processed.` (or "Starting live
  run...") and a **Stop** button (placed before the changing text so it stays under the pointer). Stop sets the cancel flag; the
  worker stops at the next callback and the window says `Live run stopped.` and keeps the previous results. A finished live run
  shows `Live run finished.` and puts its results into the window; a worker failure shows `The live run did not finish: {error}`.
  While a live run is active the level strip, scenario tabs/buttons, Run/Export/Import/Start live, override editor and highlight
  checkbox are disabled; changing the page or closing the window cancels and joins the worker. The synchronous **Run** path is
  unchanged and remains the fast path. The browser host has no worker version yet: Start live run reports that live progress with
  Stop needs the desktop app.
- **Locales:** nine new labels in English, German and Spanish (`simulate.live_start`, `simulate.live_stop`,
  `simulate.live_progress`, `simulate.live_starting`, `simulate.live_stopping`, `simulate.live_stopped`, `simulate.live_done`,
  `simulate.live_failed`, `simulate.live_unavailable`; 2653 keys each).

## Tests

- `cargo test -p layoutcraft-engine --test simulation`: 20 tests pass. New
  `simulation_reports_progress_and_stops_on_request` checks: a Level 2 callback returning false after 5 calls gives a cancelled run
  (no results, rule `cancelled`, message contains "stopped") after seeing progress with events and created tokens; an always-true
  callback gives the same JSON as `simulate_page`; Level 1 stops with `simulated_time` 0; a scenario control callback cancels too.
- `cargo test -p layoutcraft-app`: the full suite passes **450 + 1 + 5** tests. New frame test
  `process_simulate_live_run_shows_progress_and_stops` opens Process > Simulate on the minimal fixture at 2 Time, sets trigger count
  200000 and a 1-minute task, starts a slow live run (test-only 5 ms callback delay), checks progress and the Stop button, clicks
  Stop and checks `Live run stopped.` and that the old results are not replaced by a cancelled run; then runs a 3-token live run with
  Start live run and checks `Live run finished.` and the time results (3 finished, makespan 1).
- `cargo test -p layoutcraft-sim --tests` (89), `cargo test -p layoutcraft-engine --lib` (122), `layoutcraft-engine --test simulation`
  (20), engine performers 3, layoutcraft-bpmn bizagi 11, engine `bizagi_import` 2, MCP 54, enginetext 3; wasm checks for sim and
  engine, `cargo xtask provenance` (1282 files), `cargo xtask notices --check`, locale parity (2653 keys each) and `git diff --check`
  pass.

## Limits and what remains

- No token movement, canvas overlay or animation: this slice only shows textual progress and allows Stop/cancel. SIM-41 is complete as
  built (maintainer decision 2026-12-25, option 1); token movement on the canvas is optional and not built ([106](106-simulation-read-only-view.md),
  `docs/81-bpmn-loop.md`).
- Progress is reported at every sim event to the worker callback but the window only shows an update every 64 events; a run that
  finishes in very few events shows "Starting live run..." then the finished result. Cancellation is cooperative at the next
  callback; the worker runs on a copy of the package, so edits made while it runs do not affect that run (most controls are disabled
  while it runs). Level 1 simulated time is always 0.
- The browser host cannot start a live run (no worker thread version) and MCP `simulate_page` remains synchronous without progress
  or Stop. Not tried by hand in a release build and not compared with another simulator.
