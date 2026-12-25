# 82. BPMN properties, transforms and flow markers

Status: built 2026-12-24 in the BPMN implementation loop (BP-77). Scope, storage, rules, tests and limits of the dedicated BPMN element
properties window, the BPMN-aware transform commands and the default/conditional flow markers.

## What this adds

- **Process > BPMN Properties** (ribbon and the shape/connection context menu): a window over the selected BPMN element or sequence flow
  with dedicated fields for the Shape Data rows that used to need hand typing:
  - a task's task type and loop marker, and its default flow;
  - a sub-process's type (embedded, event, transaction, ad-hoc), loop marker when collapsed, and default flow;
  - a call activity's reusable target (`BPMN_Calls`) and loop marker, and its default flow;
  - an event's position, trigger, interrupting setting for start and boundary events, and the trigger's detail: reference picker for
    message, signal, error and escalation events, timer kind and value, or condition for a conditional event;
  - a gateway's type and default flow;
  - a sequence flow's condition and whether it is the default flow of its source.
- **BPMN-aware transform commands**: transform to task, to sub-process or to call activity (where the notation allows it); change task
  type, event position, trigger or interrupting setting, sub-process type, loop type and gateway type. A transform replaces the shape's
  stencil master with the matching BPMN master, so the change is visible on the page and exported; Shape Data (including documentation
  and extended attributes), local style, text, z-order and connector glue are kept.
- **Default and conditional flow markers**: the default sequence flow shows the slash at its start; a sequence flow with a condition
  (and not the default) shows the hollow diamond. Both use the stencil's existing line ends (`BeginArrow` 9 and 22), so every exporter
  and the saved drawing show them. The markers are set at BPMN import and refreshed when the condition or default changes.
- **MCP**: three tools (134 tools in all today): `get_bpmn_properties`, `set_bpmn_properties` and `transform_bpmn_element`.

## Storage and model

- The Shape Data rows of [72](72-bpmn.md) stay the storage: `BPMN_Condition`, `BPMN_Default`, `BPMN_Timer`, `BPMN_TimerKind`,
  `BPMN_Ref` and `BPMN_Calls`. `BPMN_Type` is updated when a transform changes the element and written on an inferred sequence flow when
  its condition or default is first set.
- The model export already reads those rows (`apply_details`, `name_references`); no new extension is added for these properties. A
  reference may be an existing root id or name: export writes the reference to the root of that name, adding the root if there is none.
- A transform uses `Engine::replace_shape` with the bundled BPMN stencil master for the target notation. The new shape gets the next
  shape id and keeps the old one as `OriginalID`; the old BPMN id stays in `BPMN_Id`, so documentation, attributes and links by element
  id continue to refer to it. The window returns the new shape id and the app selects it.
- A default flow is still stored on the flow (`BPMN_Default` true) and export puts it on the source. Setting a default clears the row on
  the source's other outgoing sequence flows; the engine refuses a flow that is not outgoing from the selected element.

## Rules and limits

- Every value is validated against the element's final kind before anything is written (for example, no timer on a task, no default flow
  on a parallel or event-based gateway, no trigger the stencil has no master for). A refused call changes nothing; an accepted call,
  including a transform plus row values, is one undo step.
- A transform between masters produces a new shape id, which is why the window selects it after saving. A transform to an unsupported
  combination (for example an event to a task, or an expanded sub-process holding shapes to a call activity) is refused with a sentence.
- An expanded sub-process has no repeat marker in the stencil; its loop property is not changed through this window. Collapsed
  sub-processes, tasks and call activities do have one.
- The reference picker lists the messages, signals, errors and escalations found in the page's exported model (including roots kept
  from an imported file and roots created by typed references). The reusable target picker lists the processes and global tasks in that
  model; a target id can also be typed. The window does not edit the root definitions themselves.
- A connector drawn by hand between BPMN shapes is treated as a sequence flow for these properties; an imported or exported connection
  keeps the type in `BPMN_Type` (message flows, associations and data associations show their type without the sequence-flow fields).
- The marker is the line end the stencil already draws; it is not a separate shape and cannot be moved. A flow with both a condition and
  the default flag shows the slash (the source takes it when no condition holds).

## Engine and app surface

- `rust/layoutcraft-bpmn/src/notation.rs`: `flow_marker`, name/value helpers for kinds, triggers and loops, `available_signs`,
  `transform_spec` (pure notation transform, with tests for the fallback rules).
- `rust/layoutcraft-vsdx/src/replace.rs`: keeps own Shape Data and text sections after a group shape's child shapes when replacing its master (regression note in [76](76-regressions.md)).
- `rust/layoutcraft-engine/src/bpmn_props_engine.rs`: `Engine::get_bpmn_properties`, `Engine::set_bpmn_properties`,
  `Engine::transform_bpmn_element`; row writing/removal, marker refresh through the line-end cell, rollback on refusal and
  `collapse_history` for one undo step.
- `rust/layoutcraft-app/src/bpmn_props_ui.rs`: the Process > BPMN Properties window (dedicated fields, pickers, transform buttons) and
  locale keys `bpmnprops.*` in English, German and Spanish (machine translations, marked as such in `docs/52`).
- MCP: `get_bpmn_properties` (page, shape), `set_bpmn_properties` (page, shape, properties object), `transform_bpmn_element` (page,
  shape, action, value); all take `expectedRevision` through the server's usual revision check.

## Tests

- `cargo test -p layoutcraft-bpmn --offline` (`notation` transform and marker unit tests).
- `cargo test -p layoutcraft-engine --test bpmn_properties --offline`: properties read from the public order fixture, task/sub-process/
  call activity/loop transforms and exported model, event transforms and row cleanup, refusals leaving the revision unchanged,
  default/condition editing and markers, Check Process seeing the changed rows, and save/reopen.
- `cargo test -p layoutcraft-mcp --offline`: the three tools through the MCP server and their refusals.
- `cargo test -p layoutcraft-app --bin layoutcraft-app --offline`: the window frame test.

## Limits of this step

- The window was not hand-checked in a release build by eye; no Bizagi Modeler or Visio comparison was run.
- Editing root definitions (adding or renaming a message, signal, error, escalation, process or global task) is not part of this
  window; it still belongs to the BPMN file or the reference name typed in the row.
- Transform commands do not move shapes or re-layout a sub-process; an expanded sub-process's content stays where it is.
- The marker refresh covers sequence flows whose condition or default changed through this engine API. A file edited outside the app
  keeps whatever line end it stores until its condition or default is changed or it is imported again.
