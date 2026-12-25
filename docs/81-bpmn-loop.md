# 81. BPMN implementation loop

Status: loop plan, started 2026-12-24. This is the working queue for in-scope BPMN items from the Bizagi manual analysis in the private
analysis workspace (not part of this repository), and the rules for taking them one loop at a time. It is a plan, not a promise: the
maintainer chooses the order and can drop any item.

## What "loopable" means here

An item is loopable when it can be built, tested offline and documented in one branch/PR without a person, a real device, an external
service or a proprietary file we do not own. Loopable work ends with tests, docs updated, any user-facing text in the locale tables and
the checks in `AGENTS.md` run for the crates touched. These are not loopable on their own:

- anything needing Bizagi Modeler, Visio, Word or Excel opened by a person for a manual check (recorded as "not tried" instead);
- cloud services, SharePoint, MediaWiki servers, billing and accounts (out of scope for the offline app);
- product-name, pricing and legal decisions (the maintainer decides; loop can prepare notes only);
- large new product lines such as Levels 3-4 simulation resources/calendars, canvas animation or an interactive web publishing stack
  until their design is approved in a separate note.

## Loop state (2026-12-24)

Done in the first loop iteration: **BP-75** (BPMN documentation authoring, rich-text subset, documentation in BPMN and the exports) and
**BP-76** (typed extended attributes, sharing, values, XML exchange, Bizagi mapping), see [80](80-bpmn-documentation.md). Done in the second
loop iteration: **BP-77** (dedicated BPMN element properties, reference and reusable-target pickers, BPMN-aware transform commands and
default/conditional flow markers), see [82](82-bpmn-properties.md). Done in the third loop iteration: **BP-78** (BPMN connection rules,
message-flow, pool, event-based-gateway and boundary-event checks, and legal-target advice while drawing connections), see
[83](83-bpmn-connections.md). Done in the fourth loop iteration: **BP-79** (BPMN performers and resources: role/entity definitions,
process and activity assignments, documentation columns, `.bpmn` resource roles and the default simulation resources view), see
[84](84-bpmn-performers.md). Done in the fifth loop iteration: **BP-82** (per-page export of multi-page files keeping the other pages'
elements in the model, scope of hidden-element notes, process/activity data input/output drawing, event data associations and reference
checking for kept elements), see [85](85-bpmn-multipage.md). Done in the sixth loop iteration, first slice of **BP-60/BP-80**: model-wide BPMN documentation in one
interactive HTML document (process list, search, element anchors and deep links), one Word document with a section and diagram per
page, and one CSV/Excel table with a Page column, with page selection and order, app Export entries and MCP `export` formats, see
[86](86-bpmn-model-docs.md). Done in the seventh loop iteration, second slice of **BP-60/BP-80**: built-in `default` and `classic`
documentation styles for HTML and Word, the app `Pages and title...` wizard (title, style, ordered page list with move/remove/add)
and MCP `style`, see [86](86-bpmn-model-docs.md). Done in the eighth loop iteration, third slice of **BP-60/BP-80**: a model-wide
PDF writer (cover, per-page sections, embedded diagram pictures, paginated elements table with repeated header, glossary, page
numbers; `default`/`classic` styles), the File > Export PDF entry and MCP `bpmn-model-pdf`, see [86](86-bpmn-model-docs.md). Done
in the ninth loop iteration, fourth slice of **BP-60/BP-80**: per-page element selection (`BpmnModelDocOptions`, `*_with_options`,
`bpmn_model_documentation_elements`), wizard element checklists, and MCP `elements`, see [86](86-bpmn-model-docs.md). Done in the
tenth loop iteration, fifth slice of **BP-60/BP-80**: the `--publish-doc` batch CLI (`publish.log`, continue on error),
`BpmnModelDocFormat`/`bpmn_model_documentation_export`, see [86](86-bpmn-model-docs.md). Done in the eleventh loop iteration, sixth
slice of **BP-60/BP-80**: user style JSON files (`BpmnModelDocStyle`, `custom_style`, wizard `Load style file...`, MCP style object and
`styleFile`, CLI `--style-file`), see [86](86-bpmn-model-docs.md). Done in the twelfth loop iteration, **BP-62 slice**: plain XPDL 2.2
read-only import (`layoutcraft-bpmn/src/xpdl.rs`, shared XPDL mapping, `Engine::import_xpdl` and content detection in `import_bpmn`,
app open/drop, MCP `import_bpmn`, CLI `--publish-doc`), see [87](87-xpdl.md). Done in the thirteenth loop iteration, **BP-83 slice**:
user-defined comment categories (storage in `comments.xml`, engine operations, Comments pane filter and editor, MCP
`comment_categories` and `edit_comment` category), see [88](88-comment-categories.md). Done in the fourteenth loop iteration, **BP-62 writer slice**: plain XPDL 2.2 export (`layoutcraft_bpmn::xpdl::write_xpdl`, `Engine::export_xpdl`, app Export pane and MCP `export` format `xpdl`), see [89](89-xpdl-export.md). Done in the fifteenth loop iteration, **BP-83 design**: the on-premise collaboration design note (shared bundle, per-page locks/leases, local profiles, revision/sync and conflict plan, phases and tests), see [90](90-on-prem-collaboration-design.md); no collaboration code yet, awaiting maintainer approval. Done in the sixteenth loop iteration, **BP-61 (Visio BPMN-stencil mapping)**: shape-data recognition of Visio BPMN-stencil shapes (`Engine::map_visio_bpmn`, `Engine::map_visio_bpmn_all`), replacement by LayoutCraft BPMN masters with `BPMN_*` rows and default/condition markers in one undo step, unmapped/invalid combinations reported, automatic mapping when a `.vsdx` opens in the app and MCP `open`, and the data-object collection flag on BPMN export, see [91](91-visio-bpmn-mapping.md). Done in the seventeenth loop iteration, **SIM-23 (first slice: inclusive gateway and intermediate-event delay)**: inclusive gateway split/join with activation probabilities and activation groups, optional `SIM_Duration` delays on intermediate catch/throw events at Level 2, nested inclusive split refusal and a specific standard-loop refusal, tests and docs; event-based gateway, boundary events, event sub-process semantics and a standard-loop rule remain for the next SIM-23 slice, see [92](92-simulation-inclusive-gateway.md). Done in the eighteenth loop iteration, **SIM-23 (second slice: event-based gateway and timer boundary events)**: exclusive event-based gateways with catching-event targets (Validation probability/equal routing, Time analysis shortest sampled catching-event wait, invalid/parallel targets and Level 2 probabilities refused), timer boundary events on timed activities at Level 2 (interrupting cancels host completion with elapsed host time, non-interrupting spawns a token, late timers ignored, missing duration/expanded sub-process/non-timer refusals, Validation refusal), tests and docs; event sub-process semantics and a standard-loop evaluation rule remain for the next slice, see [93](93-simulation-event-gateway-boundary.md). Done in the nineteenth loop iteration, **SIM-23 (third slice: event sub-process and standard loop)**: top-level timer event sub-processes with one timer start event (`SIM_Duration` wait; interrupting cancels other active tokens and records elapsed active activity time, non-interrupting spawns a token, late timers after the main flow do not fire, nested/non-timer/multi-start/flow-touching/Validation refusals), standard loops driven by required `SIM_LoopCount` at Levels 1 and 2 (Level 1 counts executions, Level 2 sums independently sampled durations; expanded sub-process loops refused; multi-instance still refused), tests, engine Shape Data rows and docs; **SIM-23 is complete**, see [94](94-simulation-event-subprocess-loop.md). Done in the twentieth loop iteration, **SIM-24 (message, signal and link event matching)**: all page processes simulated together with collaboration message flows counted in `flows`, intermediate message throw/catch matching by message flow or key (with queued messages and waiting tokens), signal broadcast to waiting catches by name, link throw-to-catch jumps by name, missing/ambiguous pair validation and `SIM_Duration` refusal on matching events, Level 1/2 support, tests and docs; **SIM-24 is complete**, see [95](95-simulation-message-signal-link.md).

Iteration log:
- 2026-12-24, iteration 2: **BP-77** built on branch `bpmn/properties-transforms` (PR #361, stacked on #360), see [82](82-bpmn-properties.md); next: **BP-78**.
- 2026-12-24, iteration 3: **BP-78** built on branch `bpmn/connections` (PR #362, stacked on #361), see [83](83-bpmn-connections.md); next: **BP-79**.
- 2026-12-24, iteration 4: **BP-79** built on branch `bpmn/performers` (PR #363, stacked on #362), see [84](84-bpmn-performers.md); next: **BP-82**.
- 2026-12-24, iteration 5: **BP-82** built on branch `bpmn/multipage` (PR #364, stacked on #363), see [85](85-bpmn-multipage.md); next: **BP-60/BP-80**.
- 2026-12-24, iteration 6: **BP-60/BP-80 (first slice)** built on branch `bpmn/model-docs` (PR #365, stacked on #364), see [86](86-bpmn-model-docs.md); next: **BP-60/BP-80 remaining slice (templates/styles, PDF, selection wizard)**.
- 2026-12-24, iteration 7: **BP-60/BP-80 (second slice)** built on branch `bpmn/model-docs-wizard` (PR #366, stacked on #365), see [86](86-bpmn-model-docs.md); next: **BP-60/BP-80 remaining slice (user templates, model-wide PDF, per-page element selection, batch publisher)**.
- 2026-12-24, iteration 8: **BP-60/BP-80 (third slice, model-wide PDF)** built on branch `bpmn/model-docs-pdf` (PR #367, stacked on #366), see [86](86-bpmn-model-docs.md); next: **BP-60/BP-80 remaining slice (user templates, per-page element selection, batch publisher)**.
- 2026-12-24, iteration 9: **BP-60/BP-80 (fourth slice, element selection)** built on branch `bpmn/model-docs-elements` (PR #368, stacked on #367), see [86](86-bpmn-model-docs.md); next: **BP-60/BP-80 remaining slice (user templates, batch publisher)**.
- 2026-12-24, iteration 10: **BP-60/BP-80 (fifth slice, batch CLI publisher)** built on branch `bpmn/model-docs-batch` (PR #369, stacked on #368), see [86](86-bpmn-model-docs.md); next: **BP-60/BP-80 remaining slice (user-editable templates/styles)**.
- 2026-12-24, iteration 11: **BP-60/BP-80 (sixth slice, user style files)** built on branch `bpmn/model-docs-styles` (PR #370, stacked on #369), see [86](86-bpmn-model-docs.md); next: **BP-61/BP-62/BP-63 XPDL open/export slice (BP-81 is a product decision; BP-83 not loopable)**.
- 2026-12-25, iteration 12: **BP-62 (XPDL 2.2 read-only import)** built on branch `bpmn/xpdl-import` (PR #371, stacked on #370), see [87](87-xpdl.md); next: **BP-83 comment categories small slice (other BP-83 parts need a shared-file design; BP-81 product decision; Visio mapping needs measurement and fixtures)**.
- 2026-12-25, iteration 13: **BP-83 (comment categories standalone slice)** built on branch `bpmn/comment-categories` (PR #372, stacked on #371), see [88](88-comment-categories.md); next: **maintainer decisions (2026-12-25): XPDL 2.2 export, BP-83 collaboration design, Visio BPMN mapping, SIM-23; Word templates/logos, BP-81 and `.bpm` writing out of scope**.
- 2026-12-25, iteration 14: **BP-62 (XPDL 2.2 export writer)** built on branch `bpmn/xpdl-export` (PR #373, stacked on #372), see [89](89-xpdl-export.md); next: **BP-83 on-premise collaboration design note, then BP-61/63 Visio BPMN-stencil mapping (measurement/fixtures), then SIM-23 simulation loop**.
- 2026-12-25, iteration 15: **BP-83 design note (on-premise collaboration)** built on branch `bpmn/collab-design` (PR #374, stacked on #373), see [90](90-on-prem-collaboration-design.md); no collaboration code yet; next: **BP-61/63 Visio BPMN-stencil mapping (needs measurement/fixtures) or wait for maintainer approval of the collaboration design; SIM-23 simulation loop separate**.
- 2026-12-25, iteration 16: **BP-61 (Visio BPMN-stencil mapping)** built on branch `bpmn/visio-bpmn-mapping` (PR #375, stacked on #374), see [91](91-visio-bpmn-mapping.md); next: **SIM-23 simulation loop** (separate queue); BP-83 collaboration implementation waits for maintainer approval of [90](90-on-prem-collaboration-design.md).
- 2026-12-25, iteration 17: **SIM-23 first slice (inclusive gateway and intermediate-event delay)** built on branch `sim/sim-23-inclusive-gateway` (PR #376, stacked on #375), see [92](92-simulation-inclusive-gateway.md); next: **SIM-23 remaining slice (event-based gateway, boundary events, event sub-process semantics, standard-loop rule)**, then SIM-24; BP-83 collaboration implementation still waits for maintainer approval of [90](90-on-prem-collaboration-design.md).
- 2026-12-25, iteration 18: **SIM-23 second slice (event-based gateway and timer boundary events)** built on branch `sim/sim-23-event-gateway-boundary` (PR #377, stacked on #376), see [93](93-simulation-event-gateway-boundary.md); next: **SIM-23 remaining (event sub-process semantics and standard-loop evaluation rule), then SIM-24**; BP-83 collaboration implementation still waits for maintainer approval of [90](90-on-prem-collaboration-design.md).
- 2026-12-25, iteration 19: **SIM-23 third slice (event sub-process and standard loop)** built on branch `sim/sim-23-event-subprocess-loop` (PR #378, stacked on #377), see [94](94-simulation-event-subprocess-loop.md); **SIM-23 complete**; next: **SIM-24 (message, signal and link event matching across pools)**; BP-83 collaboration implementation still waits for maintainer approval of [90](90-on-prem-collaboration-design.md).
- 2026-12-25, iteration 20: **SIM-24 (message, signal and link event matching across pools)** built on branch `sim/sim-24-message-signal-link` (PR #379, stacked on #378), see [95](95-simulation-message-signal-link.md); **SIM-24 complete**; next: **SIM-30 (resources and cost)**; BP-83 collaboration implementation still waits for maintainer approval of [90](90-on-prem-collaboration-design.md).

**Maintainer decisions (2026-12-25):** out of scope — Word `.dot`/`.docx` templates, logos and watermarks (keep the JSON style
files only); all of BP-81 (presentation mode, presentation actions, Header/Formatted Text/Custom Artifact shapes and `.bca` exchange;
PowerPoint export covers presentations); and `.bpm` writing (keep `.bpm` read-only). In scope next — BP-62 XPDL 2.2 export writer;
BP-83 on-premise collaboration design (lock/unlock, sync, conflict resolution, user profiles; design note first, then code);
BP-61/63 Visio BPMN-stencil mapping (needs public/own fixtures and a measurement); and the simulation queue starting with SIM-23
(separate loop, `docs/79-simulation.md`). The loop is reopened for these items; next up: the BP-62 XPDL 2.2 export writer,
then the BP-83 collaboration design note, then BP-61/63 Visio BPMN-stencil mapping; SIM-23 starts the separate simulation loop.
BP-62 import/export (iterations 12 and 14), the BP-83 design note (iteration 15), BP-61 Visio BPMN-stencil mapping (iteration 16) and
the three SIM-23 simulation slices (iterations 17, 18 and 19) and **SIM-24** (iteration 20) are built and complete; the next loopable item is SIM-30.

Next loopable items, in a suggested order (each gets its own branch/PR and a loop note entry when built):

| Order | Item | What is left | Loopable? | Notes / dependencies |
| --- | --- | --- | --- | --- |
| 1 | **BP-60/BP-80. Model-wide documentation publishing (six slices built; complete)** | Built: model-wide interactive HTML (process list, search, element anchors, deep links), Word with a section/picture per page, CSV/XLSX with a Page column, page selection/order, app Export entries and MCP formats; built-in `default`/`classic` styles, app `Pages and title...` wizard (title, style, order, remove/add) and MCP `style`; model-wide PDF (cover, per-page sections, embedded diagram pictures, paginated table with repeated header, glossary, page numbers) in engine, app Export and MCP; per-page element selection in engine (`BpmnModelDocOptions`, `*_with_options`), wizard element checklists and MCP `elements`; `--publish-doc` batch CLI (`publish.log`, continue on error, five formats, `BpmnModelDocFormat`/`bpmn_model_documentation_export`); user style JSON files (`BpmnModelDocStyle`, wizard `Load style file...`, MCP style object/`styleFile`, CLI `--style-file`). Word `.dot`/`.docx` templates, logos and watermarks are **out of scope** (maintainer decision 2026-12-25); Wiki/SharePoint/cloud stay out unless asked. | Done; see [86](86-bpmn-model-docs.md). | JSON style files are the way to customise the look. |
| 2 | **BP-81. Presentation actions and Bizagi-style artifacts** | Open image/Open file/Show text presentation actions in a read-only presentation mode; Header/Formatted Text/Custom Artifact types and `.bca` exchange. | **Out of scope** (maintainer decision 2026-12-25). | PowerPoint export covers presentations; avoided scope creep. |
| 3 | **BP-83. On-premise collaboration** | **Comment categories built 2026-12-25** ([88](88-comment-categories.md): categories in `comments.xml`, one category per comment, Comments pane filter/editor, engine and MCP `comment_categories`/`edit_comment` category). **Design note built 2026-12-25** ([90](90-on-prem-collaboration-design.md)): shared `.lccollab` bundle, per-page lock/lease files, local profiles, revision/hash sync plan, conflict resolution phases and tests; **no collaboration code yet**. | Comment categories done; design note done; lock/unlock/sync/conflict/profile code waits for maintainer approval of [90](90-on-prem-collaboration-design.md). | Cloud stays out of scope. |
| 4 | **BP-61 / BP-62 / BP-63.** Visio BPMN import, XPDL, `.bpm` | **BP-62 import built 2026-12-25** ([87](87-xpdl.md)); **BP-62 export built 2026-12-25** ([89](89-xpdl-export.md): XPDL 2.2 writer, `Engine::export_xpdl`, app Export pane, MCP `export` format `xpdl`, round-trip tests). **BP-61 built 2026-12-25** ([91](91-visio-bpmn-mapping.md): Visio BPMN-stencil Shape Data mapped to LayoutCraft BPMN masters and `BPMN_*` rows, one undo step, unmapped/invalid shapes reported, auto-mapping on open in the app and MCP, data-object collection export fix). `.bpm` native writing is **out of scope** (maintainer decision 2026-12-25; keep read-only). | XPDL import/export done; BP-61 Visio BPMN-stencil mapping done (measured Shape Data, gateways/pools/lanes/associations best effort and reported when unrecognised); `.bpm` writer out of scope. | See [87](87-xpdl.md), [89](89-xpdl-export.md), [91](91-visio-bpmn-mapping.md) and `BPMN2-vs-LayoutCraft.md` sections 7 and 7a. |
| 5 | **Simulation loop (separate queue): SIM-23 first, then SIM-24, SIM-30, SIM-31, SIM-40, SIM-41, SIM-42, SIM-44.** | **SIM-23 first slice built 2026-12-25** ([92](92-simulation-inclusive-gateway.md): inclusive gateway split/join with activation probabilities/groups, optional intermediate-event `SIM_Duration` delays, nested inclusive split refusal, specific standard-loop refusal, tests). **SIM-23 second slice built 2026-12-25** ([93](93-simulation-event-gateway-boundary.md): exclusive event-based gateways with catching-event targets, Validation probability/equal routing, Time analysis shortest catching-event wait, timer boundary events on timed activities at Level 2 with interrupting/non-interrupting behaviour, refusals, tests). **SIM-23 third slice built 2026-12-25** ([94](94-simulation-event-subprocess-loop.md): top-level timer event sub-processes interrupting/non-interrupting with cancellation and elapsed active-activity time, standard loops by required `SIM_LoopCount` at Levels 1 and 2, refusals, engine `SIM_LoopCount` row, tests). **SIM-23 is complete** (with documented limits: no parallel event-based, complex, multi-instance, transaction/ad-hoc, non-timer boundary/event sub-process, nested event sub-process, boundary or loop expanded sub-process). **SIM-24 built 2026-12-25** ([95](95-simulation-message-signal-link.md): all page processes simulated together, message flows counted, message throw/catch matching by flow/key, signal broadcasts to waiting catches, link jumps by name, missing/ambiguous pair validation, tests). **SIM-24 complete.** **Next:** SIM-30 resources/cost, SIM-31 calendars, SIM-40 scenarios/replications/what-if, SIM-41 live/read-only simulation view, SIM-42 BPSim, SIM-44 Excel export and pre-run check. | **In scope next (maintainer decision 2026-12-25): SIM-23 and SIM-24 complete; SIM-30 next.** Yes in slices; SIM-42 BPSim depends on reading the CC BY 3.0 spec and schemas; SIM-30/31 need BP-79 performers and calendar design. | Keep simulation as its own loop so BPMN modelling and simulation do not block each other. `docs/79` holds the current rules. |

Out of scope (do not queue): cloud collaboration, accounts and billing, MediaWiki/SharePoint connectors, Process Xchange downloads,
BPMN execution/BPEL, and copying Bizagi-specific art or text. Each is either a service, a different product, or outside what an
independent implementation may use.

## Rules for each loop iteration

1. Start from the newest section of the relevant note and re-check the LayoutCraft tree: items may already be partly built. Record what
   is already there before adding code.
2. Keep one theme per branch; engine behaviour goes in `layoutcraft-engine` or below, hosts only call it. Read `AGENTS.md` and the
   nearest nested `AGENTS.md`.
3. Tests first where practical: hand-computed or own fixtures in the repository, no third-party files or assets; report what could not
   be tried by hand.
4. Update docs in the same change: a numbered note when the behaviour is substantial, `docs/48`, `docs/07`, `docs/52`, the MCP tool
   table and oracle list when tools change, and the CHANGELOG line. Add a dated entry to `docs/76-regressions.md` for a non-obvious
   regression.
5. Every editing call is one undo step and a refused call changes nothing. Every new UI text is in `locales/en.json`, `de.json` and
   `es.json` (machine translations are acceptable and marked as such in docs/52).
6. Run the checks for the crates touched (tests, release build for app changes, provenance, notices when dependencies change, wasm
   check for engine/vsdx crates) and say what ran and what did not in the PR.
7. Stop and leave a draft PR when a check fails for a reason not caused by the change; do not weaken or skip a test to get green.
8. After each iteration add a line under "Loop state" with the date, item ids, commit/PR and the remaining next step.


## What the loop does not promise

- It cannot verify Bizagi Modeler, Visio, Word or Excel behaviour by hand; those remain "not tried" until a maintainer checks them.
- It cannot decide scope or naming; items marked product decision wait for the maintainer.
- It cannot make a partial feature sound finished: unsupported constructs are reported, not approximated.
