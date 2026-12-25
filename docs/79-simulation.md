# 79. Process simulation: scope and decisions

Status: scope decision, Level 1 and Level 2 engine core, first Level 3 resource slice, engine glue, the desktop Simulation window and the MCP `simulate_page` tool. Date: 2026-12-24; inclusive gateway and intermediate-event delay slice of SIM-23 added 2026-12-25 ([92](92-simulation-inclusive-gateway.md)); event-based gateway and timer boundary slice added 2026-12-25 ([93](93-simulation-event-gateway-boundary.md)); event sub-process and standard-loop slice added 2026-12-25 ([94](94-simulation-event-subprocess-loop.md)), completing SIM-23; message, signal and link event matching added 2026-12-25 ([95](95-simulation-message-signal-link.md)), completing SIM-24; the first SIM-30 Level 3 resource-queueing slice added 2026-12-25 ([96](96-simulation-resources.md)); the second SIM-30 slice with resource counts and costs added 2026-12-25 ([97](97-simulation-resource-costs.md)); the third SIM-30 slice with multiple resource requirements and the fourth with standard deviation, total waiting, bottleneck ranking and per-resource tabs added 2026-12-25 ([98](98-simulation-resource-requirements.md), [99](99-simulation-statistics-bottlenecks.md)), completing SIM-30; the first SIM-31 Level 4 slice with per-resource weekly calendars added 2026-12-25 ([100](100-simulation-calendars.md)); the second SIM-31 slice with a simulation start date/time, daily/monthly/yearly recurrence and holidays added 2026-12-25 ([101](101-simulation-calendar-recurrence.md)); the third SIM-31 slice with named calendar definitions, performer references and a default calendar added 2026-12-25 ([102](102-simulation-calendar-definitions.md)); the fourth SIM-31 slice with the Process > Calendars window added 2026-12-25 ([103](103-calendar-editor-window.md)), completing SIM-31; the first SIM-40 slice with named scenarios, Shape Data overrides and replications added 2026-12-25 ([104](104-simulation-scenarios-replications.md)); the second SIM-40 slice with scenario tabs/overrides and the What-If Comparison window added 2026-12-25 ([105](105-what-if-comparison-window.md)), completing SIM-40; the first SIM-41 slice with the read-only simulation view and missing-data highlights on the drawing added 2026-12-25 ([106](106-simulation-read-only-view.md)); SIM-44 with results Excel export and the pre-run Check Process gate added 2026-12-25 ([107](107-simulation-export-precheck.md)); the first SIM-42 slice with BPSim 1.0/2.0 XML read/write and `.bpm` `BPSimData.xml` import added 2026-12-25 ([108](108-simulation-bpsim.md)); the second SIM-42 slice with BPSim scenario properties and named scenario mapping added 2026-12-25 ([109](109-simulation-bpsim-scenarios.md)); the third SIM-42 slice with BPSim export in the app Export pane and MCP `export` added 2026-12-25 ([110](110-simulation-bpsim-export-app-mcp.md)); the fourth SIM-42 slice with standalone BPSim import into an open drawing (`Engine::import_bpsim_xml`) added 2026-12-25 ([111](111-simulation-bpsim-standalone-import.md)); the fifth SIM-42 slice with standalone BPSim import in Process > Simulate and MCP `import_bpsim` added 2026-12-25 ([112](112-simulation-bpsim-import-app-mcp.md)); the sixth SIM-42 slice with performer resource settings (capacity and costs) mapped to/from BPSim resource ElementParameters added 2026-12-25 ([113](113-simulation-bpsim-resource-settings.md)); the seventh SIM-42 slice with Scenario Calendar elements mapped to/from named calendar definitions added 2026-12-25 ([114](114-simulation-bpsim-calendars.md)); the second SIM-41 slice with live progress and Stop/cancel (no token movement) added 2026-12-25 ([115](115-simulation-live-progress.md)); SIM-41 marked complete by maintainer decision 2026-12-25 after that slice (read-only view, live progress and Stop; canvas token-movement animation is optional and not built). Local note for the repository;
the analysis that led here is in the private analysis workspace (not part of this repository). This note states what is built, what is
decided, what is not built and how the feature is named. Suggestions about later phases are marked as later; the built sections describe code
that exists.

## What this adds

A process simulation core in a new crate, `rust/layoutcraft-sim`, separate from `layoutcraft-bpmn` (which keeps its rule of holding the model only,
with no I/O, no drawing and no execution engine). The crate is pure Rust: no I/O, no clock, no threads, no `Instant`, so it builds for
WebAssembly like the engine crates (rule 9 of `AGENTS.md`) and gives the same result on the desktop app, the browser host and the MCP server for
the same input and seed (rule 8). The engine calls it from `layoutcraft-engine/src/simulation.rs`.

Built:

- **The process graph** (`graph.rs`): built from one or more `layoutcraft_bpmn::model::Process` values and their collaboration message flows,
  keeping element ids and names; it decides which BPMN constructs are simulated, matches message/signal/link event keys and refuses the
  others with a plain error naming the element.
- **Level 1, process validation** (`level1.rs`): tokens generated at the top-level start events travel through tasks, gateways and events; the
  result counts what passed through every sequence flow, activity and end event, how many tokens finished and where tokens stopped. Routing at
  an exclusive gateway uses the seeded generator and the probabilities of its outgoing flows; an inclusive gateway selects one or more ways out
  by activation probability and its join waits for the selected branches of the same activation group; an event-based gateway chooses one
  catching-event route by probabilities (equal shares when unset). Message events match across pools by message flow or key; signal throws
  broadcast to waiting catches of the same name; link throws jump to the matching link catch; missing pairs are refused.
- **Level 2, time analysis** (`level2.rs`): a discrete-event queue over simulated minutes. Tokens arrive at the start events and at an interval;
  activities take a sampled service time, intermediate events take an optional timer/event delay, an event-based gateway chooses the catching
  event with the shortest wait, timer boundary events interrupt or run beside their host activity, a top-level timer event sub-process runs
  beside or cancels the main flow, and standard loops sum their iterations; inclusive joins wait for the slower selected branch and parallel
  joins for the slower branch; the result reports throughput times (count, minimum, maximum, mean, population standard deviation, sum),
  per-activity waiting, service and throughput times, total waiting across activities, and the simulated time of the last finish.
- **Level 3, resource analysis** (`level2.rs` shared runner): resource pools from the model's Performers definitions with configurable
  capacity (`resourceCount`) and fixed/hourly costs (`resourceFixedCost`, `resourceHourlyCost`), activity requirement groups from
  `SIM_Resource` (AND groups, OR alternatives, quantities) or the activity's `BPMN_Performers` assignment, activity fixed cost
  (`SIM_ActivityCost`), shared FIFO queueing with all-or-nothing acquisition, activity waiting statistics, per-resource busy time, idle
  time, utilisation, acquisitions, activities served, bottleneck rank, waiting and cost rows, and run cost totals. SIM-30 is complete.
- **Named scenarios, replications and what-if comparison** (`bpmn_scenarios.rs`, `simulation.rs` engine glue, MCP and the Process >
  Simulate / What-If windows): scenarios in model metadata with optional level, seed, replication count and per-element Shape Data
  overrides, duplicate/delete, scenario runs that apply overrides without changing the drawing, replicated runs with seeds `seed + i`
  and aggregated statistics for key cells, and a two-sided comparison with differing cells marked. SIM-40 is complete.
- **Level 4, calendar analysis** (`calendar.rs` and the shared `level2.rs` runner): a repeating weekly, daily, monthly or yearly
  availability calendar per resource, inline or as a named model calendar definition with a default fallback (24/7 when none is set),
  anchored to a simulation start date/time, with whole-day holidays; queueing and work that skips closed periods, common open periods
  for several held resources, available time and calendar text in resource results. SIM-31 is complete (four slices).
- **A seeded generator** (`rng.rs`, xoshiro256** seeded with SplitMix64, owned here so no dependency is added) and **duration distributions**
  (`distribution.rs`: constant, uniform, normal clamped at zero, triangular, exponential, with a small text form and a parser).
- **Engine glue** (`Engine::simulate_page`): reads the shown page as the BPMN model `export_bpmn` writes, reads the parameters from the `SIM_*`
  Shape Data rows of the drawn elements, runs Levels 1 to 4 and returns typed results with findings that name the shape or connector each
  one is about, as JSON (`SimulationRun::to_json`), and the results as CSV (`to_csv`) or an Excel workbook (`to_xlsx`, one sheet per result
  table with the CSV columns). `simulate_page_with_control` and `simulate_page_scenario_with_control` take a progress callback (simulated
  time, tokens created/finished, events processed) and stop with a `cancelled` finding when it returns false. `Engine::export_bpsim` writes the mapped subset of the page's simulation parameters as BPSim 1.0/2.0 XML,
  `bpsim::parse_bpsim` reads that subset back, Bizagi `.bpm` import maps non-empty `BPSim*.xml` parts into Shape Data rows ([108](108-simulation-bpsim.md)), and `Engine::import_bpsim_xml(page, bytes)` applies a standalone BPSim document to an open page and its named scenarios in one undo step ([111](111-simulation-bpsim-standalone-import.md)).
- **Desktop windows**: Process > Simulate (`layoutcraft-app/src/simulation_ui.rs`): the page name, the level strip (1 Validation, 2 Time,
  3 Resources, 4 Calendars), the read-only note, the scenario name, Run, Export CSV, **Export Excel...** and the **Highlight problems on
  the diagram** checkbox, the results tables and every finding with a link that selects the shape it is about; while the checkbox is on and
  the run has error findings, the shapes and connectors they name are framed in red with a Problem tag on the canvas (read-only view,
  [106](106-simulation-read-only-view.md)). **Start live run** runs the page in a worker thread with a spinner, a progress line
  (`simulated time`, finished/created tokens, events) and a **Stop** button; Stop cancels the run and keeps the previous results; while
  live the other controls are disabled and closing the window or changing page cancels it ([115](115-simulation-live-progress.md)). Before
  running, Check Process is run for the page: its error findings block the simulation and
  are shown under **Pre-run check (Check Process)** until **Run anyway** is ticked ([107](107-simulation-export-precheck.md)). Process > Calendars (`layoutcraft-app/src/bpmn_calendars_ui.rs`): the named calendar definitions, default choice and
  resource availability matrix. Neither window changes the drawing except through accepted calendar operations.
- **MCP tool** (`simulate_page` in `layoutcraft-mcp`): runs the same engine call for a page with the level, seed and limits as arguments and
  returns the run as JSON; an error finding is an `isError` result naming its rule and shape. `export` adds `bpsim1` and `bpsim2` for the
  BPSim XML of a page, and File > Export lists the same two formats as `.bpsim` files ([110](110-simulation-bpsim-export-app-mcp.md)).
- **Tests:** unit tests in `rng.rs`, `distribution.rs` and `calendar.rs`, integration tests in `tests/level1.rs`, `tests/level2.rs`,
  `tests/events.rs`, `tests/level3.rs` and `tests/level4.rs` on hand-written BPMN processes of our own, twenty engine tests in
  `layoutcraft-engine/tests/simulation.rs` on hand-drawn and imported pages with Shape Data, app frame tests in `layoutcraft-app` and MCP
  tests in `layoutcraft-mcp`.

Not built yet: a seed field in the Simulate window, the optional animated token run with canvas token movement (SIM-41 is complete without it, maintainer decision
2026-12-25) and translation of the engine's simulation messages (new messages show in English until added to the engine tables). SIM-31 is complete in four slices: per-resource availability
calendars, 24/7 default, queueing and work skipping closed periods ([100](100-simulation-calendars.md)), start date/time,
daily/monthly/yearly recurrence and holidays ([101](101-simulation-calendar-recurrence.md)), named calendar definitions with a default
fallback ([102](102-simulation-calendar-definitions.md)), and the Process > Calendars editor window ([103](103-calendar-editor-window.md)).
SIM-40 is complete in two slices: named scenarios, Shape Data overrides, duplicate/delete, scenario runs and replicated runs with aggregated
statistics ([104](104-simulation-scenarios-replications.md)), and the scenario tabs/override editor with the side-by-side What-If
Comparison window ([105](105-what-if-comparison-window.md)). SIM-23 is complete in three slices: inclusive gateway and intermediate-event delays
([92](92-simulation-inclusive-gateway.md)), event-based gateway and timer boundary events ([93](93-simulation-event-gateway-boundary.md)), and
top-level timer event sub-processes and standard loops ([94](94-simulation-event-subprocess-loop.md)). SIM-24 is built
([95](95-simulation-message-signal-link.md)): message events and message flows across pools, signal broadcast and link throw/catch pairs by
name, and missing-pair validation. SIM-30 is complete in four slices: resource pools from performers, FIFO queueing and busy/idle/utilisation/
wait results ([96](96-simulation-resources.md)); configurable counts, resource fixed/hourly costs, activity fixed cost and run cost totals
([97](97-simulation-resource-costs.md)); multiple resource requirements with AND/OR groups and quantities
([98](98-simulation-resource-requirements.md)); and population standard deviation, total waiting, bottleneck ranking, activities served and
per-resource result tabs ([99](99-simulation-statistics-bottlenecks.md)). Parallel event-based gateways, complex gateways, multi-instance
markers, transaction and ad-hoc sub-processes, non-timer boundary events, boundaries on expanded sub-processes, event sub-processes inside
embedded sub-processes and non-timer event sub-processes remain explicit refusals; SIM-30, SIM-31, SIM-40, SIM-41, SIM-42 and SIM-44 are complete; the first SIM-41 slice (read-only view, missing-data highlights) and the second SIM-41 slice
(live progress with Stop/cancel, no token movement) are built; all simulation queue items are complete; the optional animated token run with
canvas token movement is not built and not queued (maintainer decision 2026-12-25).

## Naming and wording

- The feature is a **process simulation**: a what-if analysis of a process diagram. The words "simulation" and "what-if analysis" are used
  descriptively; a specific command name is checked against other products' names before it ships (rule 19).
- This is **not** a BPMN execution engine and makes no BPMN 2.0 execution or conformance claim. `docs/72-bpmn.md` still says execution
  semantics are out of scope; this crate does not change that.
- It is **not** a BPSim implementation and makes no BPSim conformance claim. BPSim parameter names are used as the guide for our own Shape Data
  names so that an import or export can be added later without renaming; nothing is read or written as BPSim yet.
- Results are **estimates**: one run with a fixed seed is one sample. The UI and MCP output must show the seed and say that results are estimates;
  no result is a guarantee, a service-level promise or a conformance check.

## Levels

The levels follow the usual process-simulation ladder (the analysis workspace describes the Bizagi Modeler view with the same four steps):

| Level | Name | Extra data | Results | Status |
| --- | --- | --- | --- | --- |
| 1 | Process validation | Trigger count on each top-level start event; probabilities on exclusive-gateway ways out | Tokens through each sequence flow, activity and end event; paths activated (a flow with tokens above zero); tokens finished and unfinished with where they stopped | Built in `layoutcraft-sim`, `Engine::simulate_page`, the Process > Simulate window and MCP `simulate_page` |
| 2 | Time analysis | Level 1 plus activity service times and the interval between token arrivals, constants or distributions | Throughput time per token and per activity: minimum, maximum, mean, population standard deviation, sum; waiting and service time by activity; total waiting; time of the last finish | Built in `layoutcraft-sim`, `Engine::simulate_page`, the Process > Simulate window and MCP `simulate_page` |
| 3 | Resource analysis | Level 2 plus resources, their quantities and where they are used, fixed or unit cost | Level 2 plus busy time, idle time and utilisation per resource, waiting for a resource, activities served, bottleneck ranking, cost, per-resource result tabs | Four slices built 2026-12-25: resources from Performers, FIFO queue, waiting and busy/idle/utilisation ([96](96-simulation-resources.md)); configurable counts, resource fixed/hourly costs, activity fixed cost and cost totals ([97](97-simulation-resource-costs.md)); multiple resources/AND-OR/quantity ([98](98-simulation-resource-requirements.md)); standard deviation, total waiting, bottleneck ranking and per-resource tabs ([99](99-simulation-statistics-bottlenecks.md)). **SIM-30 complete** |
| 4 | Calendar analysis | Level 3 plus weekly availability calendars per resource | Level 3 results under calendars: available open time, busy/time only while calendars are open, wall-clock activity times and waits that include closed periods; 24/7 when no calendar is defined | First slice built 2026-12-25 ([100](100-simulation-calendars.md)): weekly `calendar` text on performer definitions, 24/7 default, queueing/wake at the next opening, common open periods for several resources, available time and calendar text in results, **4 Calendars** window/CSV and MCP level `calendars` |

The levels are not sequential dependencies: a user can run a level when its data is present. All four levels exist today, in the desktop window
and through MCP.

## Parameters and where they live

The crate takes its parameters as `layoutcraft_sim::Parameters`: trigger counts, probabilities, durations and inter-arrival intervals keyed by
BPMN element id. `Engine::simulate_page` reads them from Shape Data rows on the drawn BPMN elements, the same way `BPMN_Condition`,
`BPMN_Timer` and `BPMN_Calls` are stored today. A connector's Shape Data is read from its sheet like the existing BPMN checks do.

| Shape Data row | On | Value | Simulation parameter | BPSim name |
| --- | --- | --- | --- | --- |
| `SIM_TriggerCount` | Top-level start event | Whole number, at least 1 | `Parameters::trigger_counts` | `triggerCount` |
| `SIM_Probability` | Sequence flow out of an exclusive, inclusive or event-based gateway (Validation for event-based) | Percent, 0 to 100 (exclusive share, inclusive activation probability or Validation route share) | `Parameters::probabilities` | `probability` |
| `SIM_InterArrival` | Top-level start event (Level 2) | Distribution text in minutes, or a bare number of minutes | `Parameters::inter_arrivals` | `interTriggerTimer` |
| `SIM_Duration` | Task, call activity, empty embedded sub-process, timer/plain intermediate event, timer boundary event or event sub-process start event (Level 2; optional on timer/plain intermediate events, required on timer boundary events and event sub-process start events; refused on message/signal/link events) | Distribution text in minutes | `Parameters::durations` | `processingTime` |
| `SIM_LoopCount` | Activity with a standard loop marker (Levels 1 and 2; required) | Whole number, at least 1 | `Parameters::loop_counts` | (our product rule; no BPSim equivalent) |
| `SIM_Resource` | Timed activity (Level 3) | Requirement groups separated by `;` (all required), alternatives inside a group separated by `|` (one chosen), optional quantity `Name x2`, `Name x 2`, `Name *2` or `Name*2`; names are resource ids or case-insensitive performer names | `Parameters::resource_assignments` (`Vec<Vec<ResourceNeed>>`) | resource role / selection |
| `SIM_ActivityCost` | Timed activity (Level 3) | Fixed cost number 0 or more, charged once per activity service start | `Parameters::activity_fixed_costs` | `fixedCost` |
| performer `resourceCount` | Performer definition in metadata (Level 3) | Whole number at least 1 (default 1) | `Resource::capacity` | `quantity` |
| performer `resourceFixedCost`, `resourceHourlyCost` | Performer definition in metadata (Level 3) | Numbers 0 or more (default 0): fixed per capacity unit per run; cost per busy hour | `Resource::fixed_cost`, `Resource::hourly_cost` | `fixedCost`, `unitCost` |
| performer `calendar` | Performer definition in metadata (Level 4) | A named calendar definition's id or name, or inline availability text: clauses `;` with weekly/daily day or range rules, `Monthly 1,15`/`1-5`, `Yearly 12-25`, `Holidays 2026-12-25`/`12-25`; `HH:MM-HH:MM` ranges, e.g. `Mo-Fr 08:00-17:00`; empty/null falls back to the default calendar, else 24/7 | `Resource::calendar` (`Calendar`) | `availability` / iCalendar in BPSim; our own text in these slices |
| named `calendar` definition (`calendars`) and default calendar | Model metadata (Level 4) | Calendar id, unique name, optional description and availability text; default calendar id used when a performer calendar is blank | `BpmnMeta.calendars`, `BpmnMeta.default_calendar` (resolved into `Resource::calendar`) | scenario calendar list / default availability |
| `SIM_StartDate` | Top-level start event (Level 4) | Start date and time `YYYY-MM-DD HH:MM` (or `YYYY-MM-DD` midnight); default Monday 2024-01-01 00:00 | `Parameters::simulation_start` (`SimulationStart`) | scenario start / calendar anchor |
| named scenario (`scenarios`) | Model metadata (SIM-40) | Scenario id, unique name, optional description, level, seed, replications and overrides by BPMN element id -> `SIM_*` row -> text | `BpmnMeta.scenarios`, merged over page rows for a scenario run | scenario overrides / properties |

The rows are found by the BPMN element they belong to: a shape or connector with a `BPMN_Id` row, or the id `export_bpmn` gives a hand-drawn
shape (`Shape_<shape id>`) or connector (`Flow_<connector id>`). What `Engine::simulate_page` reports:

- A text that is not the expected value (a trigger count that is not a whole number, a probability or duration that does not parse) is an error
  finding with the shape or connector it is on; no run is made.
- A missing trigger count, a missing duration on a timed activity, an unknown element, a probability on the wrong kind of flow or a duration on an
  element with no service time is an error from the crate, mapped back to the shape or connector of that element.
- A `SIM_Duration` or `SIM_InterArrival` row during a Level 1 run is a note: the row belongs to Level 2 and was not used.
- Any other `SIM_*` row is a note: it is not a parameter of this version and was ignored.
- Each note the export or the simulation produces (a call activity treated as an activity, an end event with a definition treated as plain, a
  connector that is not glued to two BPMN shapes) is a note finding, with the shape when the element maps to one.

Editing a parameter is an ordinary Shape Data edit on the drawing and undoes in one step like any other Shape Data change; `simulate_page` itself
never changes the drawing.

### Probability and activation rules

At an exclusive gateway:

1. A value on an outgoing flow is a percentage from 0 to 100. Values on the outgoing flows of one gateway may not add up to more than 100.
2. A flow marked as the gateway's default flow takes what remains; it must not also carry a probability (that is an error).
3. Explicit values are used as given. Whatever remains (100 minus the explicit values) is divided equally among the outgoing flows without a
   value. The default flow is one of them when it has no value. With no values at all, every outgoing flow gets the same share.
4. If every outgoing flow has a value, they must add up to 100 (within 0.000001). If no outgoing flow has a positive value, the run is refused.

At an inclusive gateway:

1. `SIM_Probability` on an outgoing flow is its activation probability from 0 to 100. Each outgoing flow is activated independently, so
   several flows can carry 100 and all be taken; their values need not add up to 100.
2. A flow marked as the gateway's default flow takes the remaining activation share; it must not also carry a probability (that is an error).
3. Explicit values are used as given. Whatever remains (100 minus the explicit values, not below 0) is divided equally among the outgoing flows
   without a value, including the default flow when it has no value. With no values at all, every outgoing flow gets the same share.
4. A split draws each positive flow independently (100 is always selected, 0 never). When no flow is selected, the default flow is taken if
   there is one; otherwise one flow is drawn by weight. If no outgoing flow has a positive activation probability, the run is refused.
5. The selected flows each get a token (one token reused, the others forked) and share one activation group. An inclusive gateway with several
   incoming flows waits for the tokens of the group whose selected flow can reach that gateway in the graph (at least one); it does not wait
   for branches that were not selected. When they have arrived, one token continues and the group is consumed. An inclusive gateway with no
   activation group passes arriving tokens through one at a time. If it has several outgoing flows, the firing splits again by these rules.
6. A token with an activation group that reaches an inclusive split with more than one outgoing flow is refused as a nested inclusive split
   (checked on the graph before any token moves). Tokens waiting at an inclusive join when the run ends are reported as unfinished with
   reason `waiting at an inclusive join`.
7. Condition expressions on inclusive-gateway flows are **not evaluated** either: the simulation routes by activation probabilities.

At an exclusive event-based gateway:

1. The gateway must be followed by intermediate catch events with an event definition (none events, tasks, other elements, parallel
   event-based gateways and a gateway with no outgoing flow are refused with plain errors naming the gateway).
2. In Validation (Level 1) `SIM_Probability` on its outgoing flows chooses one catching-event route with the exclusive-gateway rules
   (explicit shares must add up to 100 when all flows have one; equal shares when unset). The chosen catching event is entered and the
   other targets are not visited.
3. In Time analysis (Level 2) probabilities on event-based gateway flows are refused; the gateway samples each target catching event's
   `SIM_Duration` independently (missing duration = wait 0) and takes the target with the shortest wait. Ties go to the first outgoing
   target in model order. The chosen target is entered with that sampled wait as its service time, so its statistics and the makespan
   include the wait and the event is not sampled twice. The other targets are not visited.

At an exclusive, inclusive or event-based gateway, a condition expression (`BPMN_Condition`) on its outgoing flows is **not evaluated**; a
conditional flow out of anything else (a task, a start event, a parallel gateway) is refused as unsupported (event-based gateway flows with
conditions are refused as well). The draw is made from the seeded generator, one draw per token arrival (or per outgoing flow for an
inclusive split; one sample per catching target for an event-based gateway). The order of tokens is the order of the queue (Level 1) or of
the event queue (Level 2), so the same model, parameters and seed give identical results.

## Level 1: what the run does

- **Start.** Every top-level start event generates its trigger count of tokens. Start event definitions (none, timer, message, ...) do not
  change the count at this level: any top-level start event is a source.
- **Queue.** Tokens are processed one at a time in first-in-first-out order. A token that reaches an element counts as a visit to it (one step).
  When it leaves along one flow the same token continues at the target; when a split sends it along several ways, the token is reused for the
  first flow and forked for the others.
- **Task, call activity, intermediate event.** The token is counted for the activity and leaves along every outgoing flow. A call activity is
  simulated as a plain activity (no content is looked inside) and a note names it. Intermediate catch and throw events are pass-through nodes
  at this level; their event definitions do not delay or wait for anything (their optional `SIM_Duration` applies only to Level 2). Tasks of
  every type are treated the same at this level. A task, call activity or empty sub-process with a standard loop marker counts
  `SIM_LoopCount` visits (executions) per token and leaves once along its outgoing flows; extra iterations count toward the step limit.
- **Embedded sub-process.** Entering the sub-process counts it as an activity, then the token goes to each of its internal start events. When a
  token reaches an internal end event it is counted at that end event and leaves along the sub-process's outgoing flows. A sub-process with no
  content is a plain activity. An embedded sub-process that has content needs a start event and an end event; otherwise the model is refused.
  Timer boundary events and event sub-processes are refused at Validation because there is no time to place or trigger their timers.
- **Exclusive gateway.** One outgoing flow is chosen by the probability rules above; with no outgoing flow the token stops.
- **Inclusive gateway.** A split takes every outgoing flow activated by its activation probabilities (at least one; the default flow when none
  is selected); each selected flow gets a token and the tokens share an activation group. With several incoming flows the gateway waits for
  the selected branches of that group that can reach it, consumes them into one token and splits again if it has several outgoing flows. An
  unselected branch is not awaited; tokens from no group pass through. Nested inclusive splits are refused.
- **Event-based gateway.** One outgoing catching-event route is chosen by the probability rules above; the target catching event is entered
  and leaves along its outgoing flows (its definition does not delay or wait at Validation). Timer boundary events are refused at Validation
  because there is no time to place the timer.
- **Message, signal and link events.** Intermediate message throw events send one message along each outgoing message flow (counting that
  flow) or, with no message flow, to every message catch event with the same key (message reference, event name or id), then continue along
  their outgoing flows. A message catch consumes a pending message or waits. Signal throws broadcast to every waiting signal catch token with
  the same key and then continue; a signal with no waiting catch is lost. Link throws jump to the matching link catch at once. Missing or
  ambiguous pairs are refused before tokens move; tokens still waiting at the end are unfinished with reason `waiting for a message` or
  `waiting for a signal`. Message, signal and link events take no `SIM_Duration`.
- **Parallel gateway.** Arriving along one incoming flow (or with a single incoming flow) a token leaves along every outgoing flow. With several
  incoming flows the gateway waits until one token has arrived on each incoming flow, then consumes one from each and fires one token along
  every outgoing flow. Tokens waiting for the other ways in are not lost; when the run ends they are reported as unfinished at the gateway.
- **End events.** Reaching a top-level end event finishes the token. An end event with an event definition (terminate, error, message, ...) is
  treated as a plain end event at this level and noted by the result; its special meaning waits for a later level.
- **Dead ends.** A token at an element with no outgoing flow stops there and is reported as unfinished at that element. A run can therefore
  finish with `all_finished = false`; that is a result, not an error, and names where the tokens stopped.
- **Limits.** A run stops with a plain `LimitReached` error instead of hanging when a token exceeds `max_steps` visits (default 10,000) or when
  the run creates more than `max_tokens` tokens (default 1,000,000). Trigger tokens and tokens forked by splits and sub-process entries count
  toward the token limit.
- **Cycle in the graph.** A back edge through a gateway is allowed; a loop that never leaves the cycle hits the step limit and stops with the
  error. Multi-instance markers on activities are refused as unsupported. Standard loop markers repeat by `SIM_LoopCount` (required, at least 1;
  the BPMN loop condition is not evaluated), and a standard loop on an expanded sub-process with content is refused.

## Level 2: what the run does

- **Arrivals.** Each top-level start event still generates its trigger count of tokens. The first token arrives at simulated time 0; each further
  token arrives one sampled `SIM_InterArrival` after the one before it. Without an inter-arrival row all trigger tokens arrive at time 0. Arrival
  times are in minutes.
- **Event queue.** Events are processed in simulated-time order with a deterministic tie-break (the event created earlier goes first). The
  machine clock is never read. A token that reaches an element counts a visit and one step, against the same step and token limits as Level 1.
- **Service time.** A task, a call activity or an embedded sub-process with no content needs a `SIM_Duration`; each time a token enters, one
  duration is sampled and the token leaves along every outgoing flow at arrival time plus that duration. An intermediate catch or throw event
  takes an optional `SIM_Duration` (a timer wait or event processing time in the manual); without the row it takes no time. An embedded
  sub-process with content takes no time of its own: it is timed by its internal activities, and a duration row on the sub-process container is
  an error.
- **Event-based gateway.** Each target catching event's `SIM_Duration` is sampled independently (missing = 0); the shortest wait wins, ties go
  to the first outgoing target in model order, and the chosen target takes that wait as its service time. The other targets are not visited.
  A single outgoing catching event needs no race and still takes its wait.
- **Timer boundary events.** A timer boundary event on a timed activity (task, call activity or empty embedded sub-process) needs a
  `SIM_Duration` (its timer wait). When a token enters the host, the host's service time and each attached timer are sampled and scheduled.
  An interrupting boundary event that fires before the host finishes cancels the host completion, records the host with the elapsed time
  (arrival to interruption) and leaves along the boundary event's outgoing flows. A non-interrupting boundary event (`cancelActivity="false"`)
  fires along its outgoing flows while the host continues and counts as a new token. A timer after host completion, or at the same simulated
  time (completion events are queued first), does not fire. Boundary events on expanded sub-processes and non-timer boundary events are
  refused; boundary events are not listed in the `activities` table.
- **Standard loop activities.** A standard loop activity needs `SIM_LoopCount` (whole number at least 1); the BPMN loop condition is not
  evaluated. Its `SIM_Duration` is sampled independently for each iteration and the activity's service time is their sum. The activity's
  `tokens` is the number of token entries (one per token), and its `service` and `throughput` statistics are the total of all iterations.
  A timer boundary on the same activity can interrupt the whole loop. A standard loop on an expanded sub-process with content is refused.
- **Message, signal and link events.** The matching rules of Level 1 hold with times: a message sent before a catch token arrives is queued
  for that catch; a message throw releases a waiting catch at the throw time (the catch token continues along its outgoing flows at that
  time), and a signal throw releases all waiting catches at the throw time; a link throw schedules the matching link catch at the same
  simulated time. Message flow traversal is counted like a sequence flow (`flows` includes message flows). Waiting catch tokens still waiting
  at the end are unfinished with reason `waiting for a message` or `waiting for a signal`.
- **Timer event sub-process.** A top-level sub-process with `triggeredByEvent="true"` needs exactly one timer start event; its start
  event's `SIM_Duration` is the wait from the run start. A non-interrupting start (`isInterrupting="false"`) spawns an event sub-process
  token at the trigger time while the main flow continues; an interrupting start (the default when absent) cancels the other active
  tokens at the trigger time (active timed activities are recorded with elapsed time up to the cancellation, pending joins and timers
  are discarded) and the event sub-process token runs instead. The event sub-process's internal end event finishes that token and counts
  it in `tokens_created` and `finished_tokens`; its throughput time starts at the trigger time. A timer after the main flow has finished
  (no live tokens) does not fire. Event sub-processes inside embedded sub-processes, non-timer start events, several start events and
  sequence flows touching the event sub-process are refused; Validation refuses all event sub-processes.
- **Capacity and waiting.** Activities have unlimited capacity at this level, so a token starts service as soon as it arrives: waiting time at an
  activity is zero. Waiting that does occur is a token held at a parallel join.
- **Parallel gateway.** A join waits until one token has arrived on each incoming flow; when the last one arrives (the latest of their times) it
  fires along every outgoing flow at that time. The fired token keeps the earliest arrival time at a top-level start event of the tokens it
  joined, so its throughput time covers the whole instance. Tokens still waiting at a join when the run ends are unfinished, as in Level 1.
- **End events, dead ends, sub-processes, gateways.** The rules of Level 1 hold, with times: an internal end event of an embedded sub-process
  leaves at the same time along the sub-process's outgoing flows; a top-level end event records a finish at the token's time; a dead end leaves
  the token unfinished at that moment; exclusive and inclusive gateways draw a way out by the same probability and activation rules. An
  inclusive join fires at the latest arrival time of its selected branches and keeps the earliest top-level start time among them; tokens still
  waiting at an inclusive join when the run ends are unfinished, as in Level 1.
- **Throughput time.** For each finished top-level token, throughput time is its finish time minus its arrival time at its start event. For an
  activity, throughput time is waiting time plus service time of that visit. Each set is reported as count, minimum, maximum, mean and sum.
  `makespan` is the simulated time of the last finish at a top-level end event.
- **Limits.** The step and token limits are those of Level 1. A time limit `max_time` (default 1,000,000 simulated minutes) stops the run with a
  plain `TimeLimitReached` error naming the element that would be reached after the limit, whether it is a late arrival or an activity that
  would finish too late. A loop that never leaves its cycle hits the step limit.

## Level 3: what the run does (resource queueing and cost)

- **Resources.** Every model-wide Performers definition (BP-79) is a resource with its id, name, capacity (`resourceCount`, default 1)
  and costs (`resourceFixedCost`, `resourceHourlyCost`, default 0). No performer definitions means no resources: a Level 3 run reports a
  missing-resource finding. A resource with capacity 0 or a negative/non-finite cost is refused.
- **Claims.** A timed activity (task, call activity, empty embedded sub-process, including standard loops on one) claims a resource
  requirement from `SIM_Resource`: groups separated by `;` are all required together (AND), alternatives inside a group separated by `|`
  choose one option (OR), and an option is a resource id or case-insensitive performer name with an optional quantity written `Name x2`,
  `Name x 2`, `Name *2` or `Name*2` (default 1 unit). For example `Doctor ; Room` needs both, `Doctor | Nurse` needs either and
  `Doctor | Nurse x2 ; Room` needs Room and either Doctor or two units of Nurse. When `SIM_Resource` is absent or empty, the activity's
  `BPMN_Performers` assignment is used as required groups of one unit each. Activities without a claim run with unlimited capacity and
  zero wait. An undefined resource or alternative, a quantity of 0 or not a whole number, a quantity above capacity, an empty group, a
  requirement set that can never fit together within the capacities, a claim on a non-timed element or a Level 2 run with resources is
  refused with a finding naming the shape; `SIM_Resource` in Levels 1/2 is an unused-parameter note.
- **Queueing.** A ready activity asks for all groups at once: for each group the first option that fits free capacity is chosen, with
  backtracking to an earlier group's next alternative when a later group cannot fit. The full combination is acquired all-or-nothing (no
  resource is held while waiting for another); a resource chosen by two groups is held as the summed quantity. If the combination fits
  free capacity the activity starts service at once; otherwise it joins one shared FIFO queue. When capacity is released, waiting
  activities start from the front of the queue while their full requirement fits; a front activity still waiting for one resource blocks
  later ones (strict FIFO fairness). Service time is sampled at arrival; timer boundary waits are sampled when service starts. Activity
  `wait` stats are arrival-to-acquisition and `service`/`throughput` start at acquisition. Acquiring a quantity adds those units to the
  resource's busy units; acquisitions count one per distinct resource acquired, resource wait statistics add one sample per acquisition,
  and busy time adds `elapsed * quantity` for each held resource.
- **Interruptions.** An interrupting boundary timer or interrupting event sub-process releases the host's held units at that time (and for
  a boundary waiting activities start immediately), counting elapsed busy time per held unit; a non-interrupting boundary keeps the host's
  holdings until it finishes. An interrupting event sub-process also clears queued requests without acquisitions or wait samples.
- **Cost.** Activity fixed cost from `SIM_ActivityCost` is charged once each time a timed activity starts service for a token (after
  resource wait; once per token entry for a standard loop), including activities later interrupted; an activity cancelled while queued is
  not charged. Resource fixed cost is `capacity * resourceFixedCost` for every defined resource in the run (even if never acquired);
  resource time cost is `busy_time / 60 * resourceHourlyCost` (busy minutes / 60 * cost per hour); resource total is fixed + time.
  `Level3Results.costs` gives `activityFixedCost`, `resourceFixedCost`, `resourceUnitCost`, `totalFixedCost`,
  `totalUnitCost` and `totalCost`; each resource row has `fixedCost`, `hourlyCost`, `unitCost` and `totalCost`.
- **Results.** Level 3 adds `Level3Results.resources`: per resource id, name, capacity, busy time (sum over units), idle time
  (`horizon * capacity - busy time`, not below 0), utilisation (`busy time / (horizon * capacity) * 100`), acquisitions, `bottleneck_rank`,
  `activities` (timed activity ids that acquired it, first-acquisition order), wait statistics (count, min, max, mean, population standard
  deviation, sum over acquisitions) and the fixed/hourly/unit/total cost fields; `Level3Results.costs` holds the run cost totals. The
  horizon is the latest simulated event time. Time statistics are the Level 2 results with meaningful activity wait under resource queues
  and `total_wait` for the whole run. Every statistics object has `std_dev` (population standard deviation; zero for one sample).
- **Bottleneck ranking.** Resources that were acquired at least once are ranked from 1: utilisation descending, then resource waiting
  total descending, then busy time descending, then resource id ascending. A resource that was never acquired is not ranked (`None`/`-`).
  This is a transparent product heuristic from the run's measurements, not a causal bottleneck analysis.
- **Limits of Level 3 (SIM-30 complete).** Standard deviation is the population form over one run's samples, not across replications;
  `total_wait` is the sum over activity entries (not a per-token accumulated wait); time units remain minutes (60-minute hours) and there
  is no currency unit. Resource settings live on the Performer definition, not in `SIM_ResourceCount`/`SIM_ResourceCost` Shape Data rows.
  Requirement groups and quantities are set through `SIM_Resource` Shape Data (the window has no parameter editor yet); see
  [98](98-simulation-resource-requirements.md) and [99](99-simulation-statistics-bottlenecks.md).

## Level 4: what the run does (resource calendars)

- **Calendar definitions and resolution.** The model metadata may define named calendars (`id`, unique `name`, optional description,
  `availability`) and one default calendar. A non-empty performer `calendar` equal to a definition id or name uses that definition's
  availability; otherwise it is parsed as inline availability text; a blank performer calendar uses the default calendar when one is set;
  with none it is 24/7. Level 3 ignores calendars and the default. Definitions are edited in Process > Calendars, by MCP
  (`get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar`, `set_bpmn_default_calendar`) or the engine; performer assignments
  can be changed in the Performers window, the Calendars matrix (`set_bpmn_performer_calendars`) or MCP.
- **Calendar text and dates.** A performer's optional `calendar` is availability text in clauses separated by `;`: weekly day lists
  (`Mo`, `Tu`, `We`, `Th`, `Fr`, `Sa`, `Su`, case-insensitive, `-` ranges that wrap, `Fr-Mo`), `Daily`, `Monthly` day numbers (`1,15` or
  `1-5`, 1 to 31), `Yearly` month-days (`12-25`, `02-29` only in leap years) and `Holidays`/`Closed` whole dates (`2026-12-25` once or
  `12-25` every year); times are ranges separated by `,` (`HH:MM-HH:MM`, start included, end excluded, `24:00` allowed as end; a range
  stays within its day). Overlapping ranges are merged and each calendar needs at least one open rule. Minute 0 is the simulation start
  date/time: `SIM_StartDate` on a top-level start event (`YYYY-MM-DD HH:MM`, default Monday 2024-01-01 00:00); weekly and daily rules map
  through that start date, and monthly/yearly/holiday rules match the local simulated calendar date. No time zone, daylight saving or
  recurrence end/count exists yet. No calendar means 24/7; Level 3 (`resources`) ignores calendars; Level 4 (`calendars`) applies them.
  Invalid text/dates and requirement combinations whose calendars never overlap within 28 years from the start are refused with findings;
  Levels 1 to 3 report `SIM_StartDate` as an unused-parameter note.
- **Queueing and work.** An activity acquires its resources only when all chosen resources are open at that time; when the front queued
  activity waits for a closed resource, an internal wake-up is scheduled at the earliest next opening among its closed options (shared FIFO
  and all-or-nothing acquisition unchanged). While an activity holds resources, work progresses only during minutes when all held resources
  are open together; service work minutes are consumed across the common open intervals until the activity finishes. Activity `wait` is
  arrival-to-acquisition and `service`/`throughput` are wall-clock minutes from service start to finish or interruption, including closed
  pauses; boundary and event sub-process timers stay wall-clock and can fire while a resource is closed.
- **Resource time and results.** `busy_time` counts common open working minutes times held units; `available_time` is the resource's open
  minutes from 0 to the horizon times capacity (24/7 resources: `horizon * capacity`); `idle_time = available_time - busy_time` (not below
  0); `utilization = busy_time / available_time * 100` (0 when nothing was available). The horizon is the latest event the run actually
  processed (cancelled/stale finishes ignored). Each resource row adds `available_time` and `calendar` (the resolved availability text,
  inline, named or default, or None for 24/7);
  JSON adds `availableTime` and `calendar`; CSV adds `Available` and `Calendar`; the window adds an Available column and shows
  Calendar/Available in the resource tab. Costs use the same busy minutes (calendar work can reduce time cost). See
  [100](100-simulation-calendars.md), [101](101-simulation-calendar-recurrence.md) and
  [102](102-simulation-calendar-definitions.md).

## Scenarios and replications (SIM-40 first slice)

- **Scenario model.** `ScenarioDef` in the model metadata has id, unique name, optional description, optional level
  (`validation`/`time`/`resources`/`calendars`), seed, replication count (1 to 10 000) and overrides keyed by BPMN element id ->
  `SIM_*` row -> value text. Overrides replace or add the page's rows for that element at run time through the same parsing and findings
  as Shape Data; the drawing, performer/resource settings and calendars are not changed. The base drawing without a scenario is the
  implicit default parameter set; override ids that are not on the page are ignored.
- **Running.** `simulate_page_scenario(page, scenario, options)` runs once (scenario level and seed apply when set);
  `simulate_scenario(page, scenario, options, replications)` runs the effective replication count (explicit `replications`, else the
  scenario's count, else 1) with seeds `base_seed + i` for `i = 0..count-1`; `simulate_page_replications` does the same for the base
  drawing. `simulate_page` stays a single base run. The run result JSON adds the scenario envelope: `{level, seed, scenario,
  replications, runs[], aggregate}`. Aggregate statistics are `Stats` over runs: finished/unfinished tokens over all runs; makespan over
  runs that finished; per-run throughput mean; total waiting (Levels 2-4); total cost (Levels 3-4); per-activity wait/service/throughput
  means; per-resource available/busy time, utilisation and total cost. `aggregate` is null when any run had an error finding.
- **Comparison (`compare_scenarios`).** `Engine::compare_scenarios(page, left, right, options, replications)` runs both sides (named
  scenario or base drawing) with their effective level/seed/replications and returns `ScenarioComparison` with a `ComparisonSide` per side
  and `ComparisonCell` rows (summary finished/unfinished tokens, makespan, throughput mean, total waiting, total cost; per-activity
  wait/service/throughput means; per-resource available/busy time, utilisation and total cost means) with `left`, `right` and `changed`
  (values differ, None-versus-value counts as changed); an error finding names the side. In Process > Simulate a scenario strip
  (Drawing base + named scenarios), New/Duplicate/Delete and an override editor (add/remove `element · row = value`) run the selected
  scenario; **What-If...** opens the What-If Comparison window with left/right scenario choices, level strip, seed and a table of Element,
  Metric, Left, Right and Changed where differing rows are red and marked `changed`. See [105](105-what-if-comparison-window.md).
- **Editing and MCP.** `bpmn_scenarios_page/json`, `bpmn_scenario`, `define_bpmn_scenario` (generated `scn_N` or update by id),
  `duplicate_bpmn_scenario` (copies description, level, seed, replications and overrides; default name `<name> copy`, numbered when
  taken), `remove_bpmn_scenario`; each accepted edit is one undo step and refused calls change nothing. MCP adds `get_bpmn_scenarios`,
  `define_bpmn_scenario`, `duplicate_bpmn_scenario` and `delete_bpmn_scenario` (143 tools then; 144 with `import_bpsim` in [112](112-simulation-bpsim-import-app-mcp.md)) and `simulate_page` accepts `scenario`
  and `replications`. See [104](104-simulation-scenarios-replications.md).

## Read-only view and missing-data highlights (SIM-41 first slice)

- **Error shapes.** `SimulationRun::error_shapes()` returns the shapes or connectors named by error findings in finding order, each listed
  once; notes and errors without a shape (a page with no BPMN process, Level 3 without resource definitions) are left out. A host frames these
  in a read-only simulation view.
- **Window and drawing.** Process > Simulate shows `Read-only results: nothing in this window changes the drawing.` under the level strip and
  a **Highlight problems on the diagram** checkbox (default on, enabled when the run has error findings with shapes). While the window is
  open, the checkbox is on and the run is for the shown page, every shape or connector from `error_shapes()` is framed in the red
  `SIMULATION_PROBLEM` outline with a `Problem` tag; unchecking, closing the window or changing page removes the frames. The overlay writes
  nothing to the drawing and adds no undo step; the existing **Select shape** link still selects the shape. See
  [106](106-simulation-read-only-view.md).

## Results export and pre-run check (SIM-44)

- **Engine export.** `SimulationRun::to_csv(page_name, scenario)` holds the CSV generation moved from the app (same CRLF text, `None`
  without results); `SimulationRun::to_xlsx(page_name, scenario)` builds an `.xlsx` package with one sheet per result table (Summary,
  Activities, Resources, Costs, Sequence flows, End events, Unfinished tokens, Notes where present) using the CSV columns as inline text
  cells, and returns an `Err` without results. See [107](107-simulation-export-precheck.md).
- **Export Excel in the window.** Process > Simulate adds **Export Excel...** next to Export CSV..., enabled when the run has results; it
  saves `simulation.xlsx` through the save dialog and reports the saved path. Neither export changes the drawing or adds an undo step.
- **Pre-run check.** On every refresh the window calls `Engine::check_bpmn`; error-severity findings are listed under **Pre-run check
  (Check Process)** with select-shape links and block the simulation (`The process check found N error(s); the simulation did not run.`) until
  **Run anyway** is ticked. Warnings and notes do not block; changing page or scenario clears Run anyway. See
  [107](107-simulation-export-precheck.md).

## BPSim XML and `.bpm` simulation data (SIM-42 first slice)

- **Subset and attribution.** `bpsim.rs` reads and writes a documented subset of BPSim 1.0/2.0 `BPSimData` (element parameters
  `ProcessingTime` -> `SIM_Duration`, `TriggerCount` -> `SIM_TriggerCount`, `Probability` fraction -> percent `SIM_Probability`,
  `InterTriggerTimer` -> `SIM_InterArrival`, `FixedCost` -> `SIM_ActivityCost`, `Role` -> simple `SIM_Resource`, and resource
  ElementParameters `Quantity`/`FixedCost`/`UnitCost` on a performer name -> `resourceCount`/`resourceFixedCost`/`resourceHourlyCost`;
  Scenario `Calendar` iCalendar elements carrying `X-LAYOUTCRAFT-AVAILABILITY` -> named calendar definitions; five distribution forms;
  time units converted to minutes). Names and structure were read from the Business Process Simulation Working Group's schemas in
  https://github.com/BusinessProcessSimulation/BPSim (CC BY 3.0); no schema file is committed and this is not a BPSim conformance claim.
- **Engine and `.bpm` import.** `Engine::export_bpsim(page, version)` writes one Scenario (`scenario_1`, named after the page) from the
  page's Shape Data with notes for what it cannot write; `bpsim::parse_bpsim` returns scenarios with mapped rows and unmapped notes.
  `read_bpm_with_parts` exposes non-empty `BPSim*.xml` outer parts; `.bpm` import applies the first Scenario's rows to the drawn
  elements and reports the mapped count, unmapped items, refs not found and extra scenarios; empty scaffold parts are still ignored.
  Scenario `description`, `seed` and `replication` map to/from `ScenarioDef`; export with named scenarios writes one BPSim Scenario per
  named scenario (effective rows = page rows + overrides), and `.bpm` import keeps a single scenario's properties as a named scenario
  and maps several scenarios as named scenarios with full overrides (base drawing without BPSim rows). See [108](108-simulation-bpsim.md)
  and [109](109-simulation-bpsim-scenarios.md).

## Supported and unsupported BPMN constructs (first version)

| Construct | Behaviour at Levels 1 and 2 |
| --- | --- |
| Start events (none, timer, message, other definitions) | Token sources; trigger count required; inter-arrival interval at Level 2 |
| Tasks: none, user, service, send, receive, manual, script, business rule | Plain activity; duration required at Level 2 |
| Call activity | Plain activity, with a note that the called process is not simulated; duration required at Level 2 |
| Embedded sub-process (with content) | Simulated in its parent; no time of its own at Level 2 |
| Embedded sub-process (empty) | Plain activity; duration required at Level 2 |
| Intermediate catch and throw events | Timer/plain events pass through with optional `SIM_Duration` delay at Level 2 (timer wait or event processing time); message events match by message flow or key, signal events broadcast/wait by name, link throw jumps to the same-named link catch; message/signal/link events take no duration; waiting catches reported unfinished; missing/ambiguous pairs refused |
| End events (any definition) | Token finishes; a definition is noted and treated as plain |
| Exclusive gateway | One way out by probability and default flow |
| Inclusive gateway | Split takes one or more ways out by activation probability (default fallback); join waits for the selected branches of the same activation group and passes unselected branches by; nested inclusive splits refused |
| Parallel gateway | Split on every way out; join waits for one token on every way in |
| Sequence flow | Traversed and counted |
| Message flow between pools | All page processes with content are simulated together; a message throw sends along its message flows, counts each message flow in `flows`, and delivers to the target message catch event; ends must be a message throw event and a message catch event |
| Data objects, data store references, text annotations, associations, groups, lanes | Ignored: no effect on the token flow |
| Boundary event | Timer boundary events on timed activities at Level 2 (interrupting/non-interrupting, `SIM_Duration` wait); refused at Level 1; boundary on expanded sub-process and non-timer definitions refused |
| Event-based gateway (exclusive) | Level 1 one catching-event route by probability/equal split; Level 2 target with shortest sampled `SIM_Duration` wait (missing 0, ties model order); targets must be catching events with a definition |
| Parallel event-based gateway, complex gateway | Refused: unsupported |
| Event sub-process (`triggeredByEvent`) | Top-level timer event sub-process at Level 2 with one timer start event (`SIM_Duration` wait); interrupting cancels other active tokens, non-interrupting spawns a token; refused at Validation; nested, non-timer (including message/signal starts), multi-start and flow-touching event sub-processes refused |
| Ad-hoc sub-process, transaction sub-process | Refused: unsupported |
| Standard loop marker on an activity | `SIM_LoopCount` repeats the activity (required, >=1): Level 1 counts executions, Level 2 sums independently sampled durations; loop condition not evaluated; refused on expanded sub-processes |
| Multi-instance marker on an activity | Refused: unsupported |
| Conditional sequence flow not out of an exclusive or inclusive gateway | Refused: unsupported |
| Default flow on a task, sub-process or call activity | Refused: unsupported (use an exclusive or inclusive gateway) |
| Flow element the BPMN model does not read | Refused: unsupported |
| Process without a start event or an end event, a flow that starts or ends outside its scope, a duplicate id | Refused: invalid model |

Every refusal is an `Error` with the element id and a sentence a person can act on; no construct is approximated without saying so. The whole
process is checked before any token moves, so unsupported elements are refused even when no token would reach them.

## Results

A Level 1 run returns `Level1Results` and a Level 2 run returns `Level2Results`; each list is in graph order, in the order elements appear in the
model. `Engine::simulate_page` wraps the chosen one in `SimulationResults::Validation` or `SimulationResults::Time`.

| Field | Meaning |
| --- | --- |
| `seed` | The seed used; the same seed gives the same result |
| `trigger_tokens` | Tokens generated at the top-level start events |
| `tokens_created` | Trigger tokens plus tokens forked by splits, sub-process entries, non-interrupting boundary timers and triggered event sub-processes |
| `finished_tokens` | Tokens that reached a top-level end event |
| `unfinished_tokens` | Tokens that stopped at a dead end or wait at a parallel join |
| `all_finished` | `unfinished_tokens == 0` |
| `flows` | Per sequence flow and message flow: id, name, source id, target id, `tokens` traversed (message flows count messages sent). A flow is activated when `tokens > 0` |
| `activities` (Level 1) | Per task, sub-process, call activity and intermediate event: id, name, BPMN element name (`kind`), `tokens` entered |
| `activities` (Level 2) | Same rows plus `wait`, `service` and `throughput` statistics (count, min, max, mean, population standard deviation, sum), each empty when no token entered. A sub-process container shows zero time; an intermediate event shows its optional delay (zero when no `SIM_Duration` row); a standard-loop activity's service is the sum of its iterations; cancelled activities record elapsed time |
| `end_events` | Per end event (including sub-process and event sub-process end events): id, name, `tokens` reached |
| `stuck` | Only elements with unfinished tokens: id, name, `tokens`, `reason` (`no outgoing flow`, `waiting at a parallel join`, `waiting at an inclusive join`, `waiting for a message` or `waiting for a signal`) |
| `notes` | Things that were done in a plain way: a call activity treated as an activity, an end event with a definition treated as plain |
| `throughput` (Level 2) | Statistics of finished tokens' throughput time; empty when no token finished |
| `makespan` (Level 2) | Simulated minutes at the last finish at a top-level end event; empty when no token finished |
| `total_wait` (Level 2/3) | Sum of every activity's `wait.sum`, in minutes: zero at Level 2, total resource waiting over activity entries at Level 3 |

`finished_tokens` and `trigger_tokens` need not be equal: a parallel split can create more tokens and a parallel join consumes several into one.
Whether everything finished is `all_finished`, which is true only when no token stopped or waits.

## Engine glue

`Engine::simulate_page(page, &SimulationOptions) -> Result<SimulationRun, String>` in `layoutcraft-engine/src/simulation.rs`:

- Reads the page through `export_bpmn` and reads that text back with `layoutcraft_bpmn::read`, so the simulated model is the one the page
  exports; a hand-drawn page needs no `.bpmn` file on disk. Nothing is written or changed on the page.
- Simulates every process of the page that has nodes or flows together (all pools), connected by collaboration message flows; when the page
  has several processes, a `process-chosen` note says how many processes and message flows were simulated together. Flow nodes inside
  embedded sub-processes, event sub-processes and their flows are included, and message flows are graph flows in `flows`.
- A page with no BPMN stencil shapes (or no process with content) is not an `Err`: the run has no results and one error finding, rule
  `no-process`, with the plain message that the page has no BPMN process to simulate and that the process is drawn with the BPMN stencil. Only a
  missing document or page, or an export or read failure other than "no BPMN stencil shapes", returns `Err`.
- `SimulationOptions` has the level (`Validation`, `Time` or `Resources`), the seed, `max_steps`, `max_tokens` and `max_time`;
  `SimulationOptions::validation()`, `SimulationOptions::time()` and `SimulationOptions::resources()` give the defaults, and `Default` is
  Validation. Level `resources` is Level 3: it reads durations/inter-arrivals like Time, resource definitions (count, fixed and hourly cost)
  from the Performers metadata, activity requirement groups from `SIM_Resource` (`;` groups, `|` alternatives, `Name xN` quantity) or
  `BPMN_Performers` and activity fixed costs from `SIM_ActivityCost`, and returns `SimulationResults::Resources(Level3Results)`; JSON
  level is `"resources"` with the Time fields plus `resources` and `cost` objects.
- `SimulationRun` has the level, the seed, `results` (`None` when an error finding stopped the run) and `issues`: findings with `severity`
  (`error` or `note`), a short `rule`, a `message` and the `shape` (shape or connector id on the page) when there is one. Error rules:
  `no-process`, `invalid-parameter`, `unsupported`, `invalid-model`, `limit`. Note rules: `export`, `process-chosen` (several processes),
  `unused-parameter`, `simulation-note`.
- A missing parameter or a bad Shape Data value is therefore reported with the shape or connector it is on, ready for a host to select it and
  list it as missing data.
- `SimulationRun::to_json` gives `{level, seed, results (null when an error stopped it), issues}` with camelCase fields; each issue is
  `{severity, rule, message, shape}`.

## Desktop window: Process > Simulate

The ribbon's Process tab has a **Simulate** command next to Check Process (command id `simulateProcess`, in the Verify group). It opens the
Process Simulation window (`layoutcraft-app/src/simulation_ui.rs`), which:

- runs the shown page as soon as it opens and whenever the page shown changes, at the level picked in the strip: **1 Validation**, **2 Time**,
  **3 Resources** or **4 Calendars**; clicking another level runs it at that level;
- shows the page name, a Scenario name field (one active parameter set for now; the name is shown and exported, named scenarios come later), a
  **Run** button that runs the page again, and **Export CSV...**, enabled when the run has results;
- shows the estimate line with the seed (a single seeded run; results are estimates, not a guarantee; what was not simulated is listed
  under Notes), the summary in words (Level 1: tokens generated, finished and unfinished; Level 2/3: throughput minimum,
  maximum, mean and sum and the time of the last finish, plus total waiting time across activities), and tables of activities (Level 2/3
  add waiting, service and throughput as `min / mean ± std / max`), activated sequence flows, end events and unfinished tokens; Level 3
  adds a cost summary, a bottleneck summary line naming rank 1 with its utilisation (or a line that no resource was acquired), a tab strip
  with **Summary** and one tab per resource, a Resources table in Summary (rank, capacity, available, busy, idle, utilisation, acquisitions,
  wait, fixed/time/total cost) and a resource tab with its rank, calendar (or "24/7 (no calendar)"), metrics and costs, waiting statistics
  (count, min, max, mean, std dev, total) and the activities it served; Level 4 uses the same area at level `calendars`; CSV adds std-dev
  and total-wait columns, the resource available time, rank, served activities and calendar, and a Costs section; the Performers window edits
  the four resource settings (`resourceCount`, `resourceFixedCost`, `resourceHourlyCost`, `calendar`);
- lists errors under "Missing or invalid data" and notes under "Notes (not simulated or simplified)", each with the shape or connector id and a link that selects that
  shape on the page; an error finding leaves the results empty and the Export CSV button disabled;
- has named controls for assistive technology (the Run and Export buttons, the level choices and the Scenario field labelled by its label) and
  works by keyboard like the other windows;
- never changes the drawing: opening, running, switching the level and exporting add no undo step. Editing a parameter is an ordinary Shape Data
  edit on the page and undoes in one step; the window has no parameter editor of its own yet;
- exports the results as CSV through the usual save dialog: a summary row (with throughput std dev and total wait), an activities table
  (with the time statistics and std dev at Level 2), sequence flows, end events, unfinished tokens and notes.

On a page without BPMN shapes the window shows the plain message that there is no BPMN process to simulate. The window does not remember a
scenario between sessions yet. Below the Scenario name field, Process > Simulate has a Scenarios strip (Drawing (base) plus named
scenarios), New scenario / Duplicate / Delete scenario, and a selected scenario's parameter override editor (element, row, value; add and
remove) with one undo step per edit; **What-If...** opens the What-If Comparison window (level strip, left/right scenario choices or Base
 drawing, seed, Compare; a sides line and a table of Element, Metric, Left, Right and Changed with differing cells in red). See
[105](105-what-if-comparison-window.md).

## Desktop window: Process > Calendars

The Process tab's Verify group also has a **Calendars** command (id `bpmnCalendars`, `layoutcraft-app/src/bpmn_calendars_ui.rs`), opening
the **BPMN Calendars** window for the model-wide named calendar definitions and performer resources:

- shows the default calendar line, the definitions list (`name — availability`, with a localized default tag), **New calendar** and
  **Delete calendar**, and a form with Name, Description and Availability (localized example hint), a **Default calendar** checkbox for a
  saved calendar and **Save calendar**;
- shows the resource availability matrix: each performer with a choice of blank ("Use default (Name)" or "24/7 (no calendar)") or a named
  calendar definition; custom inline availability text is shown as custom and left untouched unless changed; **Save assignments** saves
  only changed rows in one undo step;
- each accepted edit is one undo step; the window reloads when the engine revision or page changes, never changes the drawing otherwise,
  and all labels are in English, German and Spanish. See [103](103-calendar-editor-window.md).

## MCP tool: `simulate_page`

`simulate_page` takes `page` (default 0), `level` (`validation` the default, `time`, `resources`, or `calendars`), `seed` (default 1), `maxSteps`, `maxTokens`, `maxTime`
(simulated minutes), optional `scenario` (id or name) and `replications` (1 to 10 000) and the usual `expectedRevision`. It calls `Engine::simulate_page` on the open drawing and changes nothing. When the run has
results it returns `SimulationRun::to_json` as pretty JSON; when an error finding stopped the run (a missing or invalid parameter, an
unsupported element, an invalid model or a limit) it returns an `isError` result with the rule, the message and the shape or connector id. A
page that does not exist, an unknown level or an out-of-range option is an error too. At levels `resources` and `calendars`, `SIM_Resource` Shape
Data written through `set_shape_data` supports the `;` group / `|` alternative / `Name xN` quantity syntax; `define_bpmn_performer` accepts
`calendar` for Level 4 (a calendar definition id/name or inline `Daily`, `Monthly`, `Yearly`, `Holidays` clauses), and `SIM_StartDate` on a
start shape sets the Level 4 start date/time. `get_bpmn_calendars` reads named calendar definitions and the default; `define_bpmn_calendar`
adds or updates one (`name`, `availability`, optional `id`/`description`); `delete_bpmn_calendar` removes one (clearing default and
performer references); `set_bpmn_default_calendar` sets or clears the default. JSON statistics objects include `stdDev`; time results include `totalWait`; resource rows include `availableTime`,
`calendar`, `bottleneckRank` and `activities`. With `scenario` (or `replications` > 1) the tool returns the replication envelope
`{level, seed, scenario, replications, runs, aggregate}`; named scenarios are edited with `get_bpmn_scenarios`, `define_bpmn_scenario`,
`duplicate_bpmn_scenario` and `delete_bpmn_scenario`; `import_bpsim` imports a standalone BPSim file into the page ([112](112-simulation-bpsim-import-app-mcp.md)). The tools are in `tests/oracle/tools-list.json` (144 tools in all) and in
`docs/32-mcp.md`.

## Durations

`distribution::Distribution` holds a duration in minutes. Its text form accepts an optional unit for the whole value (`s`, `min` default, `h`):

- `10 min`, `90 s`, `2 h`, or a bare number for minutes: constant.
- `constant(x)`: constant.
- `uniform(min, max)`: minimum not above maximum, both 0 or more.
- `normal(mean, std_dev)`: samples below zero are drawn as zero; mean and standard deviation 0 or more.
- `tri(min, mode, max)` (or `triangular`): 0 <= minimum <= mode <= maximum.
- `exp(mean)` (or `exponential`): mean greater than 0.

Anything else, including negative values or reversed ranges, is a plain `DistributionError`. Sampling is from the same seeded generator; the normal
form uses the Box-Muller transform and clamps at zero; the triangular form uses the inverse cumulative method. The same seed draws the same
samples. Level 2 calls these for service times and arrival intervals; Level 1 does not.

## Tests and evidence

- `cargo test -p layoutcraft-sim` runs 89 tests: 16 unit tests for the generator, the distribution text form and sampling and the calendar
  parser/date arithmetic; 5 event-matching tests (`tests/events.rs`), 33 for Level 1 (`tests/level1.rs`), 18 for Level 2
  (`tests/level2.rs`), 10 for Level 3 (`tests/level3.rs`) and 7 for Level 4 (`tests/level4.rs`) on hand-written BPMN processes of our own.
- Level 1 fixtures are worked out by hand where the route is deterministic (single path, parallel split and join, inclusive split and join
  taking every activated flow, inclusive join not waiting for an unselected branch, inclusive default fallback and probability refusals,
  nested inclusive split refusal, event-based gateway equal split/forced route and invalid targets, parallel event-based refusal, timer
  boundary refusal at Validation, standard loop count multiplying activity visits but not flows plus missing/zero/misplaced loop count and
  expanded-sub-process loop refusals, timer event sub-process Validation refusal, embedded sub-process, dead end, waiting join, loops at the
  step limit, token limit, each invalid parameter and each unsupported construct). Statistical results assert relations (both branches above
  zero, roughly the expected share, totals equal) and repeatability for a seed, not chosen random values.
- Level 2 fixtures are hand-calculated: a one-task constant duration gives exact minimum, maximum, mean and sum; two serial tasks sum their
  means; three spaced arrivals give a makespan of 25 minutes; a parallel split and join waits for the slower branch; an inclusive split and join
  waits for the slower activated branch (10 minutes) and passes an unselected branch by; an optional intermediate-event delay adds its
  minutes; an event-based gateway chooses the 3-minute catch over the 10-minute one (and the 2-minute one over 9), tie order, missing wait 0
  and probability refusal; an interrupting boundary timer cancels a 10-minute task at minute 2, a non-interrupting one spawns a token while
  the task finishes at minute 10, a late timer does not fire, a missing boundary duration is refused and a boundary on an expanded
  sub-process is refused; a standard loop sums three 5-minute iterations to 15 minutes; a non-interrupting timer event sub-process at
  minute 3 runs beside a 10-minute main task, an interrupting one cancels the main token, records its elapsed 3-minute service, leaves its
  outgoing flow untaken and finishes at minute 7, a late event sub-process timer after the main flow does not create a token, and a missing
  event sub-process timer duration is refused; a seeded distribution run repeats for the same seed and differs for another; missing and
  invalid durations and inter-arrivals, the time limit, the token limit, the step limit, an embedded sub-process and an empty one, and
  intermediate and call activities are each covered.
- Event-matching fixtures (`tests/events.rs`): a link throw jumps to the same-named link catch (2 tokens), missing signal throw, message
  catch and link catch pairs each give a plain `InvalidModel`, a signal throw broadcasts to both waiting catches beside the thrower (2
  triggers + 1 parallel fork = 3 created and 3 finished), a two-pool message flow carries the token across pools at Level 1 (every sequence
  flow and the message flow 1 token, matching by name works without a flow too), and a Level 2 message flow releases a waiting catch at
  minute 0 with a 5-minute makespan.
- Level 3 fixtures (`tests/level3.rs`): one resource capacity 1 with two simultaneous 10-minute tokens gives a 20-minute makespan, waits
  0/10 (mean 5), resource busy 20, idle 0, utilisation 100%, acquisitions 2 and resource wait 0/10/5/10; capacity 2 starts both at 0
  (makespan 10, 100% over capacity); arrivals 0 and 5 give waits 0 and 5 and busy 20; an interrupting boundary timer at minute 3 frees the
  resource so the next activity runs 3-13 (busy 13, wait max 3, interrupted flow untaken); capacity 2 at fixed 100 and hourly 60 with two
  simultaneous 10-minute tokens and activity fixed cost 5 gives resource fixed 200, time 20, resource total 220, activity fixed 10, run
  total 230; a single-server queue at fixed 50 and hourly 120 gives resource total 90; two resources required together wait all-or-nothing
  (Room not held while waiting for Doctor); OR alternatives (`Doctor | Nurse`) start two tokens side by side, pick the first listed option
  when free and backtrack to a feasible combination; a two-unit quantity on a three-unit pool queues the second token for 10 minutes, busy
  40, idle 20, utilisation 40/60*100 and time cost 40; population standard deviation is 5 for waits 0 and 10 and throughputs 10 and 20, 0
  for identical services, `total_wait` is the sum of activity waits, and a hand-calculated two-token serial process gives Doctor busy 20 /
  idle 5 / utilisation 80% / rank 1 / activities `["task_a"]`, Nurse busy 10 / idle 15 / utilisation 40% / rank 2 / activities
  `["task_b"]`, an unused Assistant unranked, and total wait 10; undefined resource or alternative, requirement on a start event, quantity
  above capacity, quantity 0, empty group, impossible requirement combination, capacity 0, negative/non-finite resource costs, activity
  fixed cost on a start event or negative activity fixed cost and Level 2 with resources/costs are refused.
- Level 4 fixtures (`tests/level4.rs`): no calendar runs 24/7 (available 10, busy 10, calendar None); a 10-hour task on
  `Mo-Fr 08:00-17:00` waits 480, finishes Tuesday 09:00 (1980), service wall-clock 1500, busy/available 600, utilisation 100%, and a
  Friday 16:00 two-hour task finishes Monday 09:00 (10620) with available 660 and busy 120; two queued 10-hour tokens give waits 480 and
  1980 (total 2460), makespan 3480, available/busy 1200; Doctor (08:00-17:00) with Room (09:00-17:00) waits 540, finishes 2100, Doctor
  available 720 / busy 600 / rank 2 and Room available 600 / busy 600 / rank 1, while disjoint calendars are refused with "never overlap"
  and Level 3 ignores calendars; a timer boundary fires at wall-clock minute 1380 while the service is paused overnight (busy 540 of
  available 540); a Friday 2024-01-05 16:00 start works 60 minutes Friday and 60 Monday (makespan 3900, available/busy 120); a Monday
  holiday delays to Tuesday 08:00 (wait 1920, makespan 1980); monthly day 15 waits to 2024-01-15 09:00 (20760) and yearly 01-02 to
  2024-01-02 09:00 (2040); yearly dates 01-01 and 12-25 never overlap and are refused.
- `cargo test -p layoutcraft-engine --test simulation` runs 18 tests (plus 3 performer tests): a hand-drawn page with Shape Data simulates without a file on disk at both
  levels; Level 2 reads duration and inter-arrival text from Shape Data; inclusive gateway probabilities, intermediate-event delays,
  event-based gateway catches, timer boundary waits, standard-loop `SIM_LoopCount` and event sub-process timer waits are read from Shape
  Data; a two-pool collaboration with a message flow simulates both processes together with the message flow counted, and a missing message
  pair is reported as an `invalid-model` finding with the catch shape; a Performers definition plus `SIM_Resource` (and the
  `BPMN_Performers` fallback) queues two tokens to a 20-minute makespan with resource busy 20 and wait mean 5, and an undefined resource is
  an `invalid-parameter` finding with the activity shape; performer `resourceCount: 2`, fixed 100 and hourly 60 plus `SIM_ActivityCost: 5`
  give a 10-minute two-server makespan, resource total 220 and run total 230 in typed results and JSON; `SIM_Resource` `Doctor ; Nurse`,
  `Doctor | Nurse`, `Team x2`/`Team*2` run as AND groups, OR alternatives and quantities, and a zero quantity or undefined alternative is
  an `invalid-parameter` finding with the activity shape; the resource run also checks `stdDev`, `totalWait`, `bottleneckRank` and
  `activities` in typed results and JSON; a performer `calendar` of `Mo-Fr 08:00-17:00` is stored (a bad calendar is refused), Level 3
  ignores it (makespan 600 on a 10-hour task) and Level 4 gives makespan 1980, total wait 480, service 1500, available/busy 600 and JSON
  level `calendars`; `SIM_StartDate` `2024-01-05 16:00` with a `Holidays 2024-01-08` calendar gives makespan 5340 and available/busy 120,
  Level 3 reports `SIM_StartDate` as an unused-parameter note and an invalid date is a finding on the start shape; named calendar
  definitions (`Day shift`, `Night shift`) resolve by name or id, a blank performer calendar falls back to the default (Day shift makespan
  1980, Night shift makespan 2820 with wait 1080 and available/busy 600) and clearing default and reference returns to 24/7 (makespan 600);
  the new `scenarios_override_rows_duplicate_and_replications_aggregate` test checks scenario overrides without changing the base page,
  scenario level/seed/replications, seed 5 and 6 runs, aggregate makespan/throughput/wait/cost/activity/resource stats (Fast and Slow),
  comparison of Fast 5 min versus Slow 7 min (makespan/service/busy cells changed, finished tokens and utilisation unchanged, 8 changed
  cells), base versus Fast and an unknown left scenario error; duplicate names and overrides, update by id and removal; the performer tests (3) include `calendar_definitions_and_performer_assignments_are_one_undo_step_each` (definition/default/assignment
  undo steps, refusals, renaming updates old name references, deleting clears default and references); a missing row or a bad value is
  reported with the shape it is about; a blank page gets the plain no-BPMN message; a Shape Data edit changes the result and undoes in one
  step; an imported BPMN drawing reads its Shape Data; unknown or higher-level rows are notes, not errors.
- The app frame test `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` (in `layoutcraft-app/src/main.rs`)
  opens the window from the action, checks the plain no-BPMN message, loads a public fixture, checks the missing trigger count in words and
  selects the start shape through the named link, checks that Run shows the Level 1 summary and table, checks the CSV text, adds a duration,
  switches to 2 Time, checks the Level 2 summary and CSV, defines a Doctor performer and sets `SIM_Resource`, switches to 3 Resources,
  checks total waiting 30, the bottleneck summary, the Doctor tab selection, rank 1 and activities served, and checks the Level 3 CSV
  std-dev, total-wait, bottleneck-rank and activities columns, sets the Doctor calendar and switches to 4 Calendars, checks total waiting
  1950 and the calendar CSV summary row, Available and Calendar columns and calendar text, and checks that running, switching level and
  exporting add no undo step and no drawing change. The new frame test
  `process_calendars_window_defines_defaults_assigns_and_removes_calendars_in_one_undo_step` opens Process > Calendars, checks the empty
  list and default line, defines a performer, saves `Day shift` (one undo step), toggles the default checkbox (one undo step), saves the
  matrix choice (one undo step) and deletes the calendar (one undo step, default and reference cleared). The third frame test
  `process_simulate_scenarios_and_what_if_comparison_mark_changed_cells` creates scenario Fast, adds an override (`t` `SIM_Duration` 5 min),
  switches to Time and checks 5-minute summary and CSV scenario name, duplicates to Fast copy, changes the override to 8 min, clicks the
  Fast tab, opens What-If..., picks Fast and Fast copy at Time seed 1, clicks Compare and checks the sides line, Changed cells 4, four
  `changed` markers, Makespan (mean) and unchanged undo depth. The ribbon tests check the new commands' ids, labels, icons and grouping.
- The MCP test `simulate_page_runs_from_shape_data_and_changes_nothing` imports a BPMN file, checks the error result naming the start shape when
  the trigger count is missing, sets Shape Data through the tool, checks the Level 1 and Level 2 JSON, defines a performer and sets
  `SIM_Resource` to run Level 3 (`level: "resources"`) with queued makespan 15, busy 15, utilisation 100%, acquisitions 3 and wait max 10,
  defines resource count/fixed/hourly costs and `SIM_ActivityCost: 2`, checks resource total 25 and run cost total 31 in JSON, defines a
  two-unit Nurse pool and sets `SIM_Resource` to `Doctor | Nurse x2` to check makespan 10, total wait 5, the Doctor/Nurse acquisitions,
  busy time, bottleneck ranks and activities in JSON, defines the Doctor calendar and runs Level 4 (`level: "calendars"`) checking
  makespan 495, total wait 1455, available/busy 15, idle 0, utilisation 100%, cost total 31 and calendar text, checks the revision staying
  the same, and the refused arguments and pages. It also checks `totalWait` 15 and wait std dev `sqrt(50/3)` in the three-token queue run
  and a dated calendar run (`SIM_StartDate` `2024-01-05 16:00`, holiday 2024-01-08, makespan 5340, available/busy 120, bad date error on
  the start shape), plus `bpmn_calendars_work_over_mcp` for the four calendar tools and `bpmn_scenarios_and_replications_work_over_mcp`
  for scenario CRUD, a scenario run envelope (Fast/Slow makespans 5/8, aggregate cost 15/18, seeds 5 and 6), base replications (seeds 3
  and 4) and refusals; `bpsim_import_tool_applies_rows_and_scenarios` checks the `import_bpsim` tool (summary, simulation and scenario
  list, refusals); MCP has 54 tests and 144 tools. The Process >
  Simulate, Process > Calendars and scenario/What-If frame tests cover Levels 3-4, the calendar editor and the comparison window; the full
  app test suite passes (450 + 1 + 5) and the en/de/es locale key sets match (2653 keys each); there is no release build or manual click
  test yet. Engine simulation tests are 20, including `simulation_reports_progress_and_stops_on_request`; the app frame test
  `process_simulate_live_run_shows_progress_and_stops` checks Start live run, progress, Stop, the stopped status and a completed live
  run's results. The app frame test `the_export_pane_offers_bpsim_xml` checks both Export pane format labels, the BPSim 1.0/2.0 XML
  namespaces, base scenario and status line; the MCP export test checks `bpsim1`/`bpsim2` text, writing a `.bpsim` file below the root and
  refusing a path above it. Engine library tests are 122, including `error_shapes_lists_each_error_shape_once_and_skips_notes_and_global_errors`; the
  BPSim tests are 10 in `layoutcraft-engine/tests/bpsim.rs` (`bpsim_round_trip_keeps_parameters_and_results`,
  `bpsim_export_reports_what_it_cannot_write`, `bpsim_import_maps_the_subset_and_reports_unmapped_items`,
  `bpm_import_applies_bpsim_data_and_reports_unmapped_parts`,
  `bpm_import_maps_multiple_bpsim_scenarios_to_named_scenarios`,
  `standalone_bpsim_import_applies_rows_and_scenarios_in_one_undo_step`,
  `standalone_bpsim_import_maps_several_scenarios_and_avoids_name_and_id_clashes`,
  `bpsim_round_trip_keeps_performer_resource_settings`,
  `bpsim_resource_settings_create_a_performer_when_none_matches`,
  `bpsim_round_trip_keeps_calendar_definitions`); the
  missing-data engine test checks `error_shapes()` for the start and task shapes, and the simulation frame test checks the read-only line,
  the red Problem frame and tag for the start shape with a missing trigger count, and that unchecking the checkbox removes both. The engine
  export test `simulation_results_export_as_csv_and_excel_workbook` checks `to_csv` sections and reads back the `to_xlsx` Summary, Activities,
  Resources, Costs, Sequence flows, End events and Notes sheets with `workbook_csv`; the frame test
  `process_simulate_precheck_blocks_invalid_diagram_until_run_anyway` checks the Check Process gate and Run anyway on
  `fixtures/public/bpmn/check-problems.bpmn`, and the existing simulation frame test checks the Export Excel... button and workbook bytes.
- Not run: the app was not looked at by hand (no release build was opened), and the Export CSV dialog was not clicked in a test (its CSV text
  is checked directly). Nothing was compared with Bizagi Modeler or any other simulator. The distribution tests are unit tests with fixed seeds;
  no timing of the machine is asserted.

## Limits of this step

- Levels 1 and 2, all four Level 3 resource slices (SIM-30 complete), all four Level 4 calendar slices (SIM-31 complete) and both SIM-40
  slices (named scenarios, overrides, replications and what-if comparison), the first SIM-41 slice (read-only simulation view framing missing-data
  shapes on the drawing), SIM-44 (results Excel export and the pre-run Check Process gate), all seven SIM-42 slices (BPSim XML, scenarios,
  resource settings, calendars, app/MCP export and import) and the second SIM-41 slice (live progress with Stop/cancel, no token movement)
  are built; **SIM-41 and the whole simulation queue are complete** (maintainer decision 2026-12-25: canvas token-movement animation is optional
  and not built; it is described here only as a later possibility).
- The Simulate window has no seed field and remembers no scenario between sessions (scenarios live in the model metadata and are selected
  through the scenario tabs or MCP); `SIM_StartDate` is set as a Shape Data row on a start event; the What-If window compares two sides at
  the selected level and seed with one run per side unless a scenario carries replications.
- Level 3 resources come from Performers metadata with configurable count and fixed/hourly costs; timed activities claim AND/OR
  requirement groups with quantities via `SIM_Resource` (or `BPMN_Performers`); activity fixed cost via `SIM_ActivityCost`; no currency
  unit; `SIM_ResourceCount`/`SIM_ResourceCost` Shape Data rows are not read. Shared FIFO waiting is strict head-of-line (a front request
  blocked on one resource holds back later ones); at Level 4 a closed resource delays the front and schedules an internal wake-up at its next
  opening. Standard deviation is the population form over one run's samples; `total_wait` sums activity waiting; bottleneck ranking is a
  deterministic utilisation/wait/busy/id order, not causal analysis. See [96](96-simulation-resources.md),
  [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md) and
  [99](99-simulation-statistics-bottlenecks.md).
- Scenarios store a product subset of properties: no author, version, base time/currency unit, duration termination property or BPSim
  storage; overrides target page elements by BPMN id and unknown ids are ignored; replication seeds are `base_seed + i` (deterministic but
  adjacent, not independent streams) and aggregate statistics need every run to have results. The What-If Comparison window compares the
  key aggregate means of two sides at a time (not every result table row); scenario description/level/seed/replications are edited through
  MCP/engine and the Simulate window runs one run of a replicated scenario with a note. See [104](104-simulation-scenarios-replications.md)
  and [105](105-what-if-comparison-window.md).
- The read-only simulation view frames error findings with shapes only (not notes or global errors) while the Simulate window is open; the
  canvas stays editable. Live progress and Stop/cancel run in a worker thread on a copy of the drawing package; token movement/canvas animation
  is optional and not built (SIM-41 complete, maintainer decision 2026-12-25); the browser host cannot start a live run and MCP stays
  synchronous. See [106](106-simulation-read-only-view.md) and [115](115-simulation-live-progress.md).
- The Excel workbook uses text cells only and fixed sheet names and has not been opened in Microsoft Excel; it is read back with the project's
  workbook reader. The pre-run gate uses Check Process errors only (warnings and notes do not block) and Run anyway is a per-window choice. See
  [107](107-simulation-export-precheck.md).
- BPSim export writes one Scenario per named scenario (or one base scenario without named scenarios) and maps description, seed,
  replication, performer resource capacity/fixed/hourly costs (performer name as `elementRef`; kinds, descriptions and per-performer
  calendar references not represented; UnitCost uses the hour-cost number directly) and named calendar definitions as Scenario Calendar
  elements with the availability text in `X-LAYOUTCRAFT-AVAILABILITY` (iCalendar recurrence rules are not converted; default calendar
  not represented), but author, version, Start, Duration and base currency are not mapped; multiple
  `.bpm` scenarios become named scenarios with full overrides and no base rows; complex `SIM_Resource` requirements, `SIM_LoopCount`
  and `SIM_StartDate` are not exported; BPSim embedded in a BPMN relationship is not read; standalone BPSim import is available through
  Process > Simulate's **Import BPSim...** button and MCP `import_bpsim` ([112](112-simulation-bpsim-import-app-mcp.md)), but the browser
  host cannot choose a BPSim file yet; MCP returns the XML without the export notes; `.bpsim` is LayoutCraft's extension for a standalone
  BPSimData file; `.bpm` writing stays out of scope; no BPSim conformance claim. See [108](108-simulation-bpsim.md), [109](109-simulation-bpsim-scenarios.md)
  and [110](110-simulation-bpsim-export-app-mcp.md).
- Calendars at Level 4 repeat from the simulation start date/time (`SIM_StartDate`, default Monday 2024-01-01 00:00) with weekly, daily,
  monthly and yearly rules and whole-day holidays; there is no time zone, daylight saving, recurrence end/count, last-day/nth-weekday
  form, partial holiday or extra open exception; work pauses when any held resource is closed, so activity `service`/`throughput` are
  wall-clock elapsed minutes while `busy_time` counts only common open working minutes; timers stay wall-clock; `available_time` is open
  minutes up to the horizon times capacity. Calendars are assigned on performer definitions, inline or by named model calendar definition
  with a default fallback, and edited in Process > Calendars; BPSim iCalendar is not built. The calendar overlap validation checks 28 years
  from the start. See [100](100-simulation-calendars.md), [101](101-simulation-calendar-recurrence.md),
  [102](102-simulation-calendar-definitions.md) and [103](103-calendar-editor-window.md).
- All page processes with content are simulated together; a page with several unrelated processes now needs a trigger count on every start
  event. Message, signal and link matching covers intermediate events and message flows between message throw and catch events; message
  start/end events, send/receive tasks, message boundary events and message/signal event sub-process starts are not matched yet. Signal
  broadcasts are not queued when no catch is waiting. See [95](95-simulation-message-signal-link.md).
- The probability, joining and timing rules above are LayoutCraft's own product definition, not BPMN execution semantics. Level 2 assumes
  unlimited activity capacity, so waiting time at an activity is zero at Level 2; Level 3 adds resource queues and meaningful activity waiting ([96](96-simulation-resources.md)).
- Inclusive join synchronization tracks one activation group per token and counts selected flows that can reach the join in the graph; nested
  inclusive splits are refused, and a selected branch that can statically reach the join but is routed away or ends elsewhere can leave the
  join token waiting (reported stuck) rather than guessing. See [92](92-simulation-inclusive-gateway.md).
- Event-based gateway support is exclusive only (parallel event-based refused); its Validation probabilities are refused at Level 2 and
  Level 2 waits come from `SIM_Duration` on the catching events (missing = 0). Timer boundary events cover timed activities only; boundaries
  on expanded sub-processes and non-timer boundary definitions wait for a later slice. See [93](93-simulation-event-gateway-boundary.md).
- Event sub-process support is top-level timer event sub-processes only (one timer start event, wait from the run start; interrupting or
  non-interrupting), with message/error/signal/conditional event sub-process starts waiting for a later slice; event sub-processes inside
  embedded sub-processes are refused. Standard loops repeat by `SIM_LoopCount`; the BPMN loop condition is not evaluated and an expanded
  sub-process cannot loop. See [94](94-simulation-event-subprocess-loop.md).
- SIM-24 message/signal/link matching is a product definition: message flows must connect message throw to message catch events, name/key
  matching is exact, signals are broadcast without queueing, links need exactly one catch per name, and tokens carry no data. See
  [95](95-simulation-message-signal-link.md).
- The engine's simulation messages are not translated in the German and Spanish engine tables yet (the window's own labels are).
- Nothing in this note claims BPMN or BPSim conformance, and results are estimates from a seeded sample.
