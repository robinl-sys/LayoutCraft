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
**BP-76** (typed extended attributes, sharing, values, XML exchange, Bizagi mapping), see [80](80-bpmn-documentation.md).

Next loopable items, in a suggested order (each gets its own branch/PR and a loop note entry when built):

| Order | Item | What is left | Loopable? | Notes / dependencies |
| --- | --- | --- | --- | --- |
| 1 | **BP-77. BPMN properties and transform commands** | Dedicated properties for the `BPMN_*` rows (condition, default, timer, reference picker for message/signal/error/escalation, call target, loop, event type), BPMN-aware transform actions (task/event type, catch/throw, transform to sub-process, sub-process type, loop type, reusable target), default-flow slash/conditional marker drawing. | Yes, in slices: first a properties window over existing rows and a reference picker, then transforms, then notation markers. | Engine first (`set_bpmn_element` helpers or existing edit ops), then app window/context menu, MCP tools, Check Process tests. No Bizagi needed. |
| 2 | **BP-78. Connection rules and message-flow checks** | Legal-target guidance while connecting BPMN shapes; Check Process rules for message-flow endpoint types (only pools, tasks/events allowed), pool boundaries, event-based start and boundary host restrictions; tests with passing and failing fixtures. | Yes. | `rust/layoutcraft-bpmn/src/check.rs` and engine/app connector drawing; the manual connection table is the rule source. |
| 3 | **BP-79. Performers and resources model** | Resource definitions (role/entity, name, description) on processes/activities, shown in documentation, reusable by simulation Level 3; share with BP-75 attribute types where sensible. | Yes (model/docs/export part); simulation use depends on SIM-30. | Could be a typed attribute convention first (a table of performers) and then a first-class model. |
| 4 | **BP-82. Multi-page BPMN export and multi-process drawing completeness** | Model-wide `.bpmn` export options or documented per-page behaviour; fix MIWG C.10.0/C.4.0/C.5.0 lost flow nodes and data/collaboration drawing. | Yes for the drawing/export fixes (own fixtures and local MIWG reference set); no Bizagi needed. | Needs care with `export_bpmn` merge rules and MIWG table; run `cargo xtask bpmn-miwg` locally when `.cache/miwg-bpmn` exists. |
| 5 | **BP-60/BP-80. Model-wide documentation publishing** | Selection/order wizard of diagrams and elements, templates/styles, model-wide HTML/DOCX/XLSX/CSV and PDF, static web site with process list/search/clickable element documentation and deep links, batch command. | Yes in slices: first model-wide HTML/Word from the existing per-page builders (no new renderer), then interactive web; PDF through print styles and a document writer if needed. | Wiki/SharePoint/cloud are out of scope unless the maintainer asks. |
| 6 | **BP-81. Presentation actions and Bizagi-style artifacts** | Open image/Open file/Show text presentation actions in a read-only presentation mode; Header/Formatted Text/Custom Artifact types and `.bca` exchange. | Yes if the maintainer wants parity; product decision first. | Bizagi extensions, not BPMN 2.0; keep our own names and no copied artwork. |
| 7 | **BP-83. On-premise collaboration** | Lock/unlock, sync, conflict resolution, comment categories and user profiles. | Not loopable without a design for shared files and conflict handling; comment categories could be a small standalone slice. | Cloud stays out of scope. |
| 8 | **BP-61 / BP-62 / BP-63.** Visio BPMN import, XPDL, `.bpm` | Visio BPMN-stencil mapping, `.xpdl` open/save, `.bpm` native writing (last one likely stays out). | Partly: XPDL open/export is loopable from the standard schemas and public fixtures; Visio mapping needs public/own fixtures and a measurement; `.bpm` writer is a product decision. | See `BPMN2-vs-LayoutCraft.md` sections 7 and 7a. |
| 9 | **Simulation loop (separate queue): SIM-23, SIM-24, SIM-30, SIM-31, SIM-40, SIM-41, SIM-42, SIM-44.** | Inclusive/event-based/timer/boundary semantics, message/signal/link matching, resources/cost, calendars, scenarios/replications/what-if, live/read-only simulation view, BPSim, Excel export and pre-run check. | Yes in slices; SIM-42 BPSim depends on reading the CC BY 3.0 spec and schemas; SIM-30/31 need BP-79 performers and calendar design. | Keep simulation as its own loop so BPMN modelling and simulation do not block each other. `docs/79` holds the current rules. |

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
