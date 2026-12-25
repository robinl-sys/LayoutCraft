# 113. BPSim resource settings: performer capacity and costs (SIM-42 sixth slice)

Status: sixth SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): performer
resource settings (`resourceCount`, `resourceFixedCost`, `resourceHourlyCost`) now map to and from BPSim resource
`ElementParameters` (Quantity, FixedCost, UnitCost), and importing a BPSim document updates existing performers or creates new ones.
Engine in `rust/layoutcraft-engine/src/bpsim.rs` and `.bpm` import in `bpmn.rs`; tests in `tests/bpsim.rs`; MCP tool description updated
(no new tool; count stays 144). No app locale change. Attribution and provenance as in [108](108-simulation-bpsim.md): schemas read
from the CC BY 3.0 BusinessProcessSimulation/BPSim repository, no schema file committed, no BPSim conformance claim.

## What is built

- **Model (`BpsimResource`):** `BpsimScenario.resources` maps a resource name/id to `BpsimResource { count, fixed_cost, hourly_cost }`.
  Parsing an `ElementParameters` whose `ResourceParameters` has a `Quantity` (whole number at least 1) or whose `CostParameters` has a
  `UnitCost`, and no `Role` parameter, treats it as a resource definition: `Quantity` -> `count`, `FixedCost` -> `fixed_cost`,
  `UnitCost` -> `hourly_cost` (no longer reported as unmapped). Currency units are still noted and ignored. Negative costs are noted and
  skipped. An activity's `ElementParameters` (with `Role` parameters, or only `FixedCost`) keeps its old mapping (`Role` -> `SIM_Resource`,
  a single Role with a Quantity becomes `Name xN`, several Roles with a Quantity note it as unmapped, `FixedCost` -> `SIM_ActivityCost`,
  `UnitCost` on an activity is noted as unmapped).
- **Export (`Engine::export_bpsim`):** every performer definition with a resource setting (`resourceCount`, `resourceFixedCost` or
  `resourceHourlyCost`) is written into each Scenario as `ElementParameters elementRef="<performer name>"` with
  `<ResourceParameters><Quantity><NumericParameter value="N"/>` (the default capacity 1 is written when only costs are set) and
  `<CostParameters>` with `FixedCost`/`UnitCost` `FloatingParameter`s. The performer **name** is the `elementRef` so that activity
  `SIM_Resource` values using that name resolve after a round trip; a performer without a name falls back to its id. A note says that
  performer kinds, descriptions and calendars are not represented in BPSim in this mapping, and only counts and costs were exported.
  Performers without any setting are not written.
- **Import (`.bpm`, standalone engine/MCP/app):** `bpsim_parts_import` collects the first Scenario's resource settings (later
  scenarios with different settings are noted and ignored); `apply_bpsim_resources_to_meta` updates an existing performer matched by
  id or by name (without case) or creates a new Role performer named after the reference (`perf_N` id when the name is not a valid
  performer id; a note says it was created). In the standalone JSON summary a new `resources` list names the performers touched. If a
  resource has only `FixedCost` and no `Quantity` or `UnitCost` it cannot be told from an activity fixed cost and maps to
  `SIM_ActivityCost` as before.
- **MCP `import_bpsim` description:** the tool returns the summary including `resources` (still 144 tools).

## Tests

- `cargo test -p layoutcraft-engine --test bpsim`: 9 tests pass, including two new ones.
  - `bpsim_round_trip_keeps_performer_resource_settings`: defines Doctor with capacity 2, fixed 10 and hourly 60, exports BPSim 2.0
    and checks the `ElementParameters` XML, the resource note, parsed `BpsimResource` values and no UnitCost unmapped note; imports the
    XML into a drawing that already has a Doctor performer, checks the summary `resources: ["Doctor"]`, the existing performer is
    updated (same id, no duplicate) and the Level 3 simulation JSON is identical before and after.
  - `bpsim_resource_settings_create_a_performer_when_none_matches`: imports a Nurse resource (quantity 3, fixed 12.5, unit 20) into
    a drawing without that performer, checks the created performer (`id` Nurse, settings) and the note.
  - The `.bpm` single-scenario test now also has a Doctor resource element and checks the created performer (count 2, fixed 15).
- `layoutcraft-engine --lib` 122, engine simulation 19 + performers 3, layoutcraft-bpmn `bizagi` 11, engine `bizagi_import` 2, sim 89,
  MCP 54, app 449 + 1 + 5, enginetext 3; wasm checks for sim and engine, `cargo xtask provenance` (1280 files), `cargo xtask notices --check`,
  locale parity (2644 keys each) and `git diff --check` pass.

## Limits and what remains

- Performer kinds (role/entity), descriptions and calendars are not represented in BPSim: the name travels as `elementRef`, the
  settings as Quantity/FixedCost/UnitCost. UnitCost is written and read as the same number as `resourceHourlyCost` (LayoutCraft's
  mapping; BPSim's baseTimeUnit semantics for unit cost are not converted).
- Resource settings are global in LayoutCraft: with several BPSim Scenarios the first Scenario's resource settings are used and
  differences in later scenarios are noted. A resource element with only FixedCost (no Quantity/UnitCost) is indistinguishable from
  an activity fixed cost. There is no `Role` definition mapping for performers (activity Roles map to `SIM_Resource`).
- BPSim calendars (iCalendar) were added in the next SIM-42 slice ([114](114-simulation-bpsim-calendars.md)); complex `SIM_Resource` requirements and `SIM_LoopCount`/`SIM_StartDate`
  are not exported; BPSim embedded in a BPMN relationship is not read; `.bpm` writing stays out of scope. The animated live run with
  Start/Stop remains the other open SIM-41 item and still waits for design approval. Not checked against an XSD validator or Bizagi
  Modeler.
