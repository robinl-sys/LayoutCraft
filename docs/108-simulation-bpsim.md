# 108. BPSim 1.0/2.0 XML read/write and `.bpm` BPSimData.xml import (SIM-42 first slice)

Status: first SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389): an engine
reader/writer for a documented subset of BPSim 1.0 and 2.0 `BPSimData`, and Bizagi `.bpm` import now reads non-empty `BPSim*.xml`
parts into the drawing's simulation Shape Data instead of ignoring them. Engine module `rust/layoutcraft-engine/src/bpsim.rs`; `.bpm`
parts exposed by `rust/layoutcraft-bpmn/src/bizagi.rs`; tests in `rust/layoutcraft-engine/tests/bpsim.rs`. No app, locale or MCP change
yet (tool count stays **143**). This is LayoutCraft's own subset and product mapping, **not** a BPSim implementation or a BPSim
conformance claim; nothing was compared with Bizagi's stored simulation results.

## Attribution and provenance

The BPSim 1.0 and 2.0 element and attribute names, namespaces and value shapes were read from the Business Process Simulation
Working Group's published schemas `BPSim v1.0.xsd` and `BPSim v2.0.xsd` in https://github.com/BusinessProcessSimulation/BPSim
(CC BY 3.0; the working group's specification is also at https://www.bpsim.org). No schema file, sample or text is copied into this
repository; `bpsim.rs` is our own reader and writer for the subset below. The schemas were consulted only as reference and are not
committed.

## What is built

- **Parser (`bpsim::parse_bpsim`):** reads a `BPSimData` XML document in either the BPSim 1.0 namespace
  (`http://www.bpsim.org/schemas/1.0`) or the 2.0 namespace (`http://www.bpsim.org/schemas/2.0`) into `BpsimDocument { version,
  scenarios }`; each `BpsimScenario` carries id, name, optional description, mapped `SIM_*` rows by BPMN element id and a list of
  everything not mapped. A wrong root, unknown namespace, unreadable XML or a document with no Scenario is a plain error. BPMN
  element refs are matched by their local name after any namespace prefix. `baseTimeUnit` and every parameter's `timeUnit` are
  converted to minutes (`ms`, `s`, `min`, `hour`, `day`, `year`).
- **Supported element parameters (both versions):**

  | BPSim element parameter | LayoutCraft row | Mapping |
  | --- | --- | --- |
  | `TimeParameters/ProcessingTime` | `SIM_Duration` | `FloatingParameter`/`NumericParameter` value, `UniformDistribution`, `NormalDistribution`, `TriangularDistribution` or `NegativeExponentialDistribution` becomes the matching distribution text (`constant`, `uniform(min, max)`, `normal(mean, std)`, `tri(min, mode, max)`, `exp(mean)`), in minutes |
  | `ControlParameters/TriggerCount` | `SIM_TriggerCount` | whole number at least 1 |
  | `ControlParameters/Probability` | `SIM_Probability` | BPSim fraction 0..1 becomes our percentage 0..100 |
  | `ControlParameters/InterTriggerTimer` | `SIM_InterArrival` | same distributions as ProcessingTime, in minutes |
  | `CostParameters/FixedCost` | `SIM_ActivityCost` | non-negative number; a `currencyUnit` is noted and ignored |
  | `ResourceParameters/Role` | `SIM_Resource` | one StringParameter value per Role; several Roles are joined with `; ` as required groups |

  Other distributions (LogNormal, Poisson, Weibull, Beta, Binomial, TruncatedNormal, Erlang, Gamma, User), other time parameters
  (TransferTime, QueueTime, WaitTime, SetUpTime, ValidationTime, ReworkTime, LagTime, Duration, ElapsedTime), Condition, UnitCost,
  Selection, Availability, Quantity, PriorityParameters, PropertyParameters, VendorExtension, Scenario Calendar, scenario
  attributes other than id/name/description and ScenarioParameters Start/Duration/Warmup/baseCurrencyUnit are reported in
  `BpsimScenario.notes` and skipped, never silently dropped.
- **Writer (`Engine::export_bpsim(page, version)`):** writes a `BPSimData` document in the requested version with one Scenario
  (`id="scenario_1"`, named after the page), `ScenarioParameters baseTimeUnit="min"` and `ElementParameters` for the page's
  shapes and connectors that have mapped `SIM_*` Shape Data rows (`SIM_TriggerCount`, `SIM_Probability` written as a fraction,
  `SIM_InterArrival`, `SIM_Duration`, `SIM_ActivityCost` and a simple single `SIM_Resource` with quantity 1). It returns
  `BpsimExport { version, xml, notes }`; notes list what could not be written (`SIM_Resource` with groups, alternatives or a
  quantity above 1, `SIM_LoopCount`, `SIM_StartDate`, named scenarios, invalid values, other `SIM_*` rows). The drawing is not
  changed.
- **`.bpm` import (`read_bpm_with_parts` and `import_bpmn`):** the Bizagi reader now returns the non-empty `BPSim*.xml` outer parts
  (empty scaffold parts are still reported as ignored). Engine import parses each part with `parse_bpsim`, applies the **first
  Scenario's** mapped rows to the drawn shapes and connectors by BPMN element id (as ordinary Shape Data rows), and reports a
  summary line (`"BPSimData.xml" is BPSim 1.0 data: scenario "..." (id) mapped N parameter(s).`), unmapped notes, element refs not
  found in the imported model and additional scenarios (only the first is mapped). A part that is not valid BPSim is reported, not
  fatal to drawing the process.

## Tests

- `cargo test -p layoutcraft-engine --test bpsim`: 4 tests pass.
  - `bpsim_round_trip_keeps_parameters_and_results` exports a hand-drawn process with trigger count, inter-arrival normal
    distribution, task uniform duration, activity fixed cost, a Doctor role and flow probabilities 30/70 as both BPSim 1.0 and 2.0,
    checks the 1.0 XML values (`FloatingParameter value="0.3"`, `UniformDistribution`, `NormalDistribution`), parses both back with
    no notes and applies the rows to a second drawing, then checks the Level 3 resource simulation JSON is identical before and
    after.
  - `bpsim_export_reports_what_it_cannot_write` checks notes for a complex `SIM_Resource`, `SIM_StartDate` and named scenarios and
    that the unmapped resource is not written.
  - `bpsim_import_maps_the_subset_and_reports_unmapped_items` reads a BPSim 2.0 document with `baseTimeUnit="hour"` (normal 1/0.5
    hours -> `normal(60, 30)`, exponential mean 2 -> `exp(120)`, probability 0.25 -> 25, two Roles -> `Doctor; Nurse`, FixedCost
    3.5, and notes for seed, currency, Start, WaitTime, Quantity, UnitCost, Calendar, VendorExtension and an unsupported
    GammaDistribution), and checks wrong namespace, empty document and non-XML errors.
  - `bpm_import_applies_bpsim_data_and_reports_unmapped_parts` adds a self-authored `BPSimData.xml` to the public minimal `.bpm`
    fixture in memory, checks the mapped rows on the start and task shapes, the mapped count line, the missing element ref note,
    unmapped WaitTime/Calendar notes, and that an empty scaffold is reported as ignored.
- `cargo test -p layoutcraft-bpmn --test bizagi` (11) and `cargo test -p layoutcraft-engine --test bizagi_import` (2) still pass. The English/German/Spanish engine text tables (`locales/engine.*.json`) were updated for the reworded `.bpm` ignored-parts note and the new empty-scaffold note (`enginetext::tests` 3 pass).
- `cargo test -p layoutcraft-engine --lib` (122), engine simulation 19 and performers 3, sim 89, MCP 53, app 448 + 1 + 5 pass
  unchanged; wasm check, provenance (1275 files), notices, locale parity (2634 keys) and `git diff --check` pass.

## Limits and what remains

- Single scenario only in this first slice: export wrote `scenario_1` from the page's rows (named scenarios were noted, not written);
  `.bpm` import mapped the first scenario only. The second SIM-42 slice adds description/seed/replication and named scenario mapping
  ([109](109-simulation-bpsim-scenarios.md)); author, version, base currency, Start, Duration and Warmup still stay unmapped.
- Resource definitions from performer metadata (capacity, fixed/hourly costs) and calendars (BPSim Calendar / iCalendar) are not
  mapped; only a simple single-resource `Role` on an activity maps to `SIM_Resource`. Complex requirement expressions are not
  exported. `SIM_LoopCount` and `SIM_StartDate` are not exported.
- Only a standalone `BPSimData` document is read; BPSim data embedded in a BPMN `relationship` extension is not read yet. The third
  SIM-42 slice adds app Export and MCP `bpsim1`/`bpsim2` formats ([110](110-simulation-bpsim-export-app-mcp.md)); the fourth adds the
  engine standalone import `Engine::import_bpsim_xml` into an open page ([111](111-simulation-bpsim-standalone-import.md)); `.bpm` writing
  stays out of scope (maintainer decision), so export is BPSim XML text.
- No BPSim conformance claim; nothing is checked against the XSD validator and nothing was compared with Bizagi Modeler's stored
  results. The next loop steps are the remaining SIM-42 slice (app/MCP export, scenario mapping, resource calendars) and then the
  rest of the queue.
