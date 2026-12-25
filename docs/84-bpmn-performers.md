# 84. BPMN performers and resources

Status: built 2026-12-24 in the BPMN implementation loop (BP-79). Scope, model, storage, interchange, documentation, simulation
readiness, tests and limits of the performer/resource definitions.

## What this adds

- **Performer definitions:** model-wide business **Role** or **Entity** definitions with an id, a name and a description
  (`PerformerDef` in `layoutcraft-engine/src/bpmn_performers.rs`). Names are unique without case; ids are stable and safe in a Shape
  Data row. Definitions can be added, edited, moved in order and removed.
- **Assignments:** performers can be assigned to a **process** (for a pool, or a process drawn without a pool) and to an **activity**
  (any task kind, sub-process or call activity). Other elements (events, gateways, flows, data, artifacts, lanes) are refused with a
  plain sentence. An assignment is an ordered list of definition ids without duplicates.
- **Process > Performers window:** a dedicated window (ribbon command **Performers**, id `bpmnPerformers`, Process > Verify) with the definitions list and form (name, kind, description), New/Remove/Move up/Move down,
  process selector and process performer check boxes, activity performer check boxes for the selected activity, Save assignments, and
  the default simulation resources line. UI labels in English, German and Spanish (machine translations).
- **Documentation:** process documentation lists the process's performers; the elements table gains a **Performers** column (after
  Documentation, before attribute columns) when any row has performers, in HTML, CSV, XLSX and DOCX. The column is omitted when no
  element has performers, so existing documents without performers keep their columns.
- **Simulation readiness:** the definitions are also returned as `defaultResources` (the manual: "By default the Performers defined in
  the process documentation are defined as resources"). Since 2026-12-25 (SIM-30, [96](96-simulation-resources.md), [97](97-simulation-resource-costs.md))
  the definitions carry optional `resourceCount`, `resourceFixedCost` and `resourceHourlyCost` settings edited in the Performers window and
  through `define_bpmn_performer`; Level 3 simulation reads these definitions and the process/activity assignments.
- **MCP:** six tools, making 134 in all: `get_bpmn_performers`, `define_bpmn_performer`, `delete_bpmn_performer`,
  `move_bpmn_performer`, `set_bpmn_process_performers`, `set_bpmn_element_performers`.

## Storage and interchange

- Definitions and process assignments live in the document metadata part (`layoutcraft/bpmn-metadata.json`, `BpmnMeta.performers`
  and `BpmnMeta.process_performers`), carried in model JSON as `bpmnMetadata` and kept through `.vsdx` save and reopen.
- Activity assignments live in the activity shape's `BPMN_Performers` Shape Data row (`;` separated performer ids; empty for none).
  The row is reserved from extended attributes and survives a BPMN master transform like the other Shape Data rows.
- `.bpmn` export writes standard `<resource id="…" name="…">` roots (the description as `<documentation>`, the role/entity kind as
  `lcd:kind` in our own extension namespace) and `<performer><resourceRef>…</resourceRef></performer>` elements on processes and
  activities. Import reads the same resource roots and performer references back; unknown references are ignored with a note and are
  not written back. Other attributes or children of an existing resource root are kept; the managed elements are rewritten in the
  definition and assignment order.
- `.bpm` import is unchanged: its custom attributes and descriptions are mapped, but XPDL performer/resource definitions are not read
  yet (recorded as a limit).

## Rules and limits

- Every definition edit and every assignment batch is validated before writing: unknown ids, duplicate names, invalid kinds or a
  non-activity shape refuse the whole call and change nothing. A definition edit or assignment save is one undo step; removing a
  definition also removes its process assignments and its `BPMN_Performers` rows on every page in one undo step.
- An imported `.bpmn` resource without `lcd:kind` defaults to Role (BPMN has no standard role/entity attribute); a resource with an
  invalid id or a duplicate id is ignored with a note.
- The window and the new engine messages were not checked by eye in a release build; the performer engine error texts are not in the
  German and Spanish engine tables yet. Nothing was compared with Bizagi Modeler or Visio.
- Simulation Level 3 (resources, availability, costs, queues) is not built in this step; the performer definitions and assignments
  are ready for it (`SIM-30`).

## Engine and app surface

- `rust/layoutcraft-engine/src/bpmn_performers.rs`: pure definition/snapshot types, validation, row parsing and tests.
- `rust/layoutcraft-engine/src/bpmn_performers_engine.rs`: `Engine::bpmn_performers_page`, `bpmn_performers_json`,
  `define_bpmn_performer`, `remove_bpmn_performer`, `move_bpmn_performer`, `apply_bpmn_performer_edits`,
  `set_bpmn_process_performers`, `set_bpmn_element_performers`; `.bpmn` import/export mapping and documentation helpers.
- `rust/layoutcraft-app/src/bpmn_performers_ui.rs`: Process > Performers window; `main.rs` ribbon/dispatch/frame glue;
  locale keys `bpmnperformers.*`, `cmd.bpmnPerformers`.
- `rust/layoutcraft-bpmn` model/reader/writer unchanged (resource roots and performer elements travel as kept root/activity/process
  elements); `layoutcraft-engine/src/bpmn.rs` calls the import/export hooks and adds performers to the documentation exports.
- MCP: six tools above in `layoutcraft-mcp/src/lib.rs` and `tests/oracle/tools-list.json` (134 tools).

## Tests

- `cargo test -p layoutcraft-engine --test bpmn_performers --offline`: definitions, validation and refusals, process/activity
  assignment, one-step batch undo, documentation outputs, `.vsdx` save/reopen, `.bpmn` export/import roundtrip, clearing, removing
  and moving; imported resource roots with `lcd:kind`/description/default role and unknown reference handling.
- `cargo test -p layoutcraft-mcp --offline`: the six tools and their refusals.
- `cargo test -p layoutcraft-app --bin layoutcraft-app --offline`: `process_performers_window_defines_and_assigns_performers_in_one_undo_step`.
- `cargo test -p layoutcraft-engine --offline` (existing documentation, BPMN and connection tests stay green; the new Performers
  column appears only when a performer is assigned, so documents without performers keep their columns).
