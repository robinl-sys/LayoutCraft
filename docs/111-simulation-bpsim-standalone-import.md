# 111. Standalone BPSim import into an open drawing (SIM-42 fourth slice)

Status: fourth SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389):
`Engine::import_bpsim_xml(page, bytes)` applies a standalone BPSim 1.0/2.0 `BPSimData` XML document to the drawing's existing page and
named scenarios in one undo step. Engine in `rust/layoutcraft-engine/src/bpsim.rs`; tests in
`rust/layoutcraft-engine/tests/bpsim.rs`. The fifth slice adds the app **Import BPSim...** button and MCP `import_bpsim` tool ([112](112-simulation-bpsim-import-app-mcp.md)); tool count is 144. Attribution and provenance as in
[108](108-simulation-bpsim.md): schemas read from the CC BY 3.0 BusinessProcessSimulation/BPSim repository, no schema file committed,
no BPSim conformance claim.

## What is built

- **`Engine::import_bpsim_xml(page, bytes)`:** parses the document with `parse_bpsim` (wrong root/namespace, unreadable XML or no
  Scenario is a refused error that changes nothing) and applies it to `page`:
  - **One BPSim Scenario:** its mapped rows are written as `SIM_*` Shape Data rows on the shapes and connectors on the page whose BPMN
    element id (or `Shape_<visio>` / `Flow_<visio>` fallback id) matches the `elementRef`; rows named by the document replace existing
    rows on that element, other rows on the element and on other elements stay. When the Scenario has a name, description, seed or
    replication, it is also added to the model metadata as a named scenario (`scn_N`, unique id and name against existing scenarios,
    description/seed/replications kept, no overrides). Element refs that are not elements of the page and unmapped items are returned
    in `notes`, not applied.
  - **Several BPSim Scenarios:** no rows are written to the base page (its existing rows stay untouched; a note says so when the page
    already had `SIM_*` rows) and each Scenario is added as a named scenario whose overrides hold its complete mapped rows; ids are
    allocated (`scn_N`) avoiding existing scenario ids, names are made unique against existing named scenarios with ` (2)`, ` (3)` and
    cut to the scenario name limit, descriptions are cut with a note, and a scenario failing `ScenarioDef` validation is noted and
    skipped.
  - **One undo step:** row edits and the metadata write are merged with `collapse_history`, so one Undo takes back every row and
    every scenario the import added/changed, and Redo applies them again; a refused import adds no undo step.
  - **Result:** a JSON summary string `{page, pageName, version ("BPSim 1.0"/"BPSim 2.0"), rows (base rows written), elements (BPMN
    ids written, sorted), scenarios (added "name (id)" strings), resources (performer names touched, since [113](113-simulation-bpsim-resource-settings.md)), calendars (touched calendar names, since [114](114-simulation-bpsim-calendars.md)), notes}`.
- **`page_element_targets` helper:** builds the BPMN element id -> shape or connector Visio id map for a page (labels excluded,
  fallback ids as in `export_bpsim`), so the import can apply rows to shapes and connectors exactly as the exporter reads them.

## Tests

- `cargo test -p layoutcraft-engine --test bpsim`: 7 tests pass.
  - `standalone_bpsim_import_applies_rows_and_scenarios_in_one_undo_step` imports a BPSim 2.0 Scenario into an imported inline process,
    checks the JSON summary (`rows` 2, elements `a`/`s`, scenario `Imported (scn_1)` with description, seed 5, replication 2), the
    Shape Data rows on the start and task, that the import is one undo step, that undo removes rows and scenario, redo restores them,
    and that invalid XML is refused without an undo step.
  - `standalone_bpsim_import_maps_several_scenarios_and_avoids_name_and_id_clashes` starts with an existing base duration row and an
    existing scenario named `One`, imports two BPSim 1.0 scenarios, checks no base rows were added, the existing base row stayed, the
    imported scenarios became `One (2)` (`scn_2`, 5 min) and `Two` (`scn_3`, 8 min) with a note about keeping base rows, that
    `simulate_page_scenario` gives makespans 5 and 8, and that one undo removes both imported scenarios while keeping the prior row.
- `layoutcraft-engine --lib` 122, engine simulation 19 + performers 3, layoutcraft-bpmn `bizagi` 11, engine `bizagi_import` 2, sim 89,
  MCP 53, app 449 + 1 + 5, enginetext 3; wasm checks for sim and engine, `cargo xtask provenance` (1278 files),
  `cargo xtask notices --check`, locale parity (2639 keys) and `git diff --check` pass.

## Limits and what remains

- The fifth SIM-42 slice adds the app **Import BPSim...** button and MCP `import_bpsim` tool ([112](112-simulation-bpsim-import-app-mcp.md)).
  There is no import of BPSim embedded in a BPMN `relationship` extension.
- The same subset as the earlier slices: resource definitions from performer metadata (capacity, fixed/hourly costs) and BPSim
  calendars (iCalendar) are still not mapped, complex `SIM_Resource` requirements and `SIM_LoopCount`/`SIM_StartDate` are not
  exported, scenario attributes other than name/description/seed/replication (author, version, Start, Duration, base currency) stay
  unmapped and reported, and `.bpm` writing stays out of scope.
- A multi-scenario standalone import leaves the base page's own rows in place (they are not part of the BPSim scenarios); import into
  a clean page or use one Scenario for base rows. `.bpsim` is LayoutCraft's standalone extension; no XSD validator or Bizagi Modeler
  comparison was run and nothing was tried by hand in a release build.
- The animated live run with Start/Stop remains the other open SIM-41 item and still waits for design approval.
