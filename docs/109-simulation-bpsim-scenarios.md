# 109. BPSim scenario properties and named scenarios (SIM-42 second slice)

Status: second SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): BPSim 1.0/2.0
Scenario attributes (description, seed, replication) and named scenarios now map both ways between `BPSimData` and LayoutCraft's
`ScenarioDef` metadata, and `.bpm` import maps several BPSim scenarios to named scenarios instead of keeping only the first. Engine module
`rust/layoutcraft-engine/src/bpsim.rs`; `.bpm` import in `rust/layoutcraft-engine/src/bpmn.rs`; tests in
`rust/layoutcraft-engine/tests/bpsim.rs`. No app, locale or MCP change (tool count stays **143**). This is LayoutCraft's own subset and
product mapping, **not** a BPSim implementation or conformance claim; nothing was compared with Bizagi's stored results.

## Attribution and provenance

As for the first slice ([108](108-simulation-bpsim.md)): the BPSim 1.0 and 2.0 element, attribute and namespace names were read from
the Business Process Simulation Working Group's published `BPSim v1.0.xsd` and `BPSim v2.0.xsd` in
https://github.com/BusinessProcessSimulation/BPSim (CC BY 3.0; specification also at https://www.bpsim.org). No schema file, sample or
text from that repository is committed; `bpsim.rs` is our own code.

## What is built

- **Scenario attributes (`bpsim::parse_bpsim`):** each `BpsimScenario` now also carries `seed: Option<u64>` (a non-negative BPSim
  `seed` whole number) and `replications: Option<u64>` (a BPSim `replication` from 1 to 10000); invalid or out-of-range values are
  noted and left out. `description` was already read. `author`, `vendor`, `version`, `inherits`, `result`, `created`, `modified` and
  `baseCurrencyUnit` remain noted as unmapped, as do ScenarioParameters `Start`/`Duration`/`Warmup` and `Calendar`.
- **Export with named scenarios (`Engine::export_bpsim(page, version)`):** when the model has named `ScenarioDef`s, the writer creates
  one BPSim `Scenario` per definition instead of the single base scenario:
  - `id`, `name`, `description` (when not empty), `seed` (when set and within BPSim's signed 64-bit range; larger values are noted and
    left out) and `replication` (when set);
  - ElementParameters from the scenario's **effective rows**: the page's `SIM_*` Shape Data rows merged with the scenario's overrides
    (the same merge a scenario run uses); override rows for elements without base rows are included;
  - a scenario `level` is a LayoutCraft setting with no BPSim equivalent and is noted as not exported;
  - without named scenarios the writer keeps writing one `scenario_1` scenario named after the page, as in the first slice.
  The `BpsimExport.notes` for named scenarios are prefixed `Scenario "<name>": ...`; the drawing is not changed.
- **`.bpm` import (`bpsim::bpsim_parts_import`, called from `import_bpmn`):**
  - **One BPSim Scenario in the parts:** its mapped rows still become the base drawing's `SIM_*` Shape Data rows. When the scenario
    has a name, description, seed or replication, it is also stored as a named `ScenarioDef` (`scn_1`, same name, description, seed
    and replications, no overrides) so its properties are kept and it appears in the scenario tabs. The summary line stays
    `"BPSimData.xml" is BPSim 1.0 data: scenario "..." (id) mapped N parameter(s).`
  - **Several BPSim Scenarios:** the base drawing gets **no** BPSim rows (the scenarios are independent); every scenario becomes a
    named `ScenarioDef` (`scn_1`, `scn_2`, ...) whose overrides hold its complete mapped rows, with its name, description, seed and
    replications. Names are trimmed, control characters replaced, cut to the scenario name limit (120) and made unique with ` (2)`,
    ` (3)` when needed; descriptions are cut to 2000 characters with a note; a scenario failing ScenarioDef validation is noted and
    skipped. Each scenario gets a summary line ending `mapped N parameter(s) as named scenario "<name>" (<id>).`, element refs not
    in the imported model are noted per scenario, and a final note says the base drawing has no BPSim rows.
  - Empty `BPSim*.xml` scaffold parts are still reported as ignored, and malformed BPSim parts are still reported without failing the
    drawing import.

## Tests

- `cargo test -p layoutcraft-engine --test bpsim`: 5 tests pass.
  - `bpsim_export_reports_what_it_cannot_write` now defines a named scenario `Fast` (description "Quick path", seed 7, replication 3,
  override `a` `SIM_Duration` 2 min) and checks the exported Scenario attributes and id `scn_1`, that named scenarios replaced the base
  scenario, that the override is in the scenario rows and that the complex resource/`SIM_StartDate` notes are still reported.
  - `bpsim_import_maps_the_subset_and_reports_unmapped_items` checks `seed` and `replication` are mapped (`Some(7)`, `Some(3)`) and no
  longer reported unmapped.
  - `bpm_import_applies_bpsim_data_and_reports_unmapped_parts` adds description, seed and replication to the single `.bpm` scenario and
  checks they become the named scenario `scn_1` with no overrides while the base rows are still applied.
  - New `bpm_import_maps_multiple_bpsim_scenarios_to_named_scenarios` imports a `.bpm` with two scenarios (`One` 5 min seed 5
  replication 2, `Two` 8 min), checks the base drawing has no `SIM_Duration`, the two `ScenarioDef`s and their overrides, and that
  `simulate_page_scenario` gives makespan 5 and 8 minutes.
  - `bpsim_round_trip_keeps_parameters_and_results`, `layoutcraft-bpmn --test bizagi` (11) and engine `bizagi_import` (2) still pass.
- Engine lib 122, engine simulation 19 + performers 3, sim 89, MCP 53, app 448 + 1 + 5, enginetext 3; wasm checks for sim and engine,
  provenance (1276 files), notices, locale parity (2634 keys) and `git diff --check` pass.

## Limits and what remains

- The third SIM-42 slice adds the app Export pane and MCP `bpsim1`/`bpsim2` formats ([110](110-simulation-bpsim-export-app-mcp.md));
  the fourth adds the engine standalone import into an open page ([111](111-simulation-bpsim-standalone-import.md)); there is still no
  app/MCP standalone import entry and no BPSim embedded in a BPMN `relationship` extension; `.bpm` writing stays out of scope.
- Scenario properties are the subset LayoutCraft models: id, name, description, seed and replication. Author, version, vendor,
  creation/modification dates, inherits/result, currency, ScenarioParameters Start/Duration/Warmup and BPSim `Calendar`s stay unmapped
  and reported.
- One `.bpm` with several scenarios gives each scenario complete overrides; because `ScenarioDef` overrides cannot remove base rows,
  the base drawing deliberately has no BPSim rows in that case. Scenario names/ids are normalised to LayoutCraft's metadata limits.
- Resource definitions from performer metadata (capacity, fixed/hourly costs), BPSim calendars, complex `SIM_Resource` groups and
  `SIM_LoopCount`/`SIM_StartDate` export remain for the next SIM-42 slice; the remaining SIM-41 animated live run still waits for design
  approval.
