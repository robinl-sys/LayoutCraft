# 83. BPMN connection rules and message-flow checks

Status: built 2026-12-24 in the BPMN implementation loop (BP-78). Scope, rules, drawing advice, tests and limits of the BPMN connection
legality checks and the message-flow, pool, event-based-gateway and boundary-event rules.

## What this adds

- **Connection rules (`layoutcraft-bpmn/src/connections.rs`)**: one table shared by Check Process and the drawing advice. It classifies
  each BPMN element (pool, task, sub-process, call activity, intermediate/start/boundary/end event, gateway, lane, data, artifact) and
  answers whether two ends may be connected, what the connection becomes (`sequenceFlow`, `messageFlow`, `dataAssociation`,
  `association`) and in plain words why not. A connector that already has a kind keeps it when an end is moved.
- **Check Process (`layoutcraft-bpmn/src/check.rs`)**:
  - `message-flow-endpoint`: a message flow end is a gateway, lane, data object/store, text annotation, group, association, sequence flow,
    message flow or another element that is not a Pool, Task, Sub-Process, Call Activity or Event. The message names the element and its
    kind; the old `flow-end-missing` is kept for an id that does not exist at all.
  - `message-flow-same-pool`: both ends belong to the same pool or process (including a pool shape and an element inside it, and two
    nodes in one process without pools).
  - `message-flow-no-pool`: a valid message flow end is not inside a participant's process (and is not a pool shape itself); message flows
    run between pools.
  - `event-gateway-incoming`: an event-based gateway that starts a process (`instantiate="true"` or the parallel event-based gateway)
    has an incoming sequence flow. The manual says these exclusive/parallel event-based gateways "must have NO incoming transitions"; a
    plain event-based gateway inside a pool may have one.
  - `boundary-event-host` extended: a boundary event attached to an activity in another process or sub-process is refused (it must be in
    the same scope), besides the existing missing host and non-activity host checks.
  - `boundary-event-interrupting`: an error, cancel or compensation boundary event marked non-interrupting (`cancelActivity="false"`);
    these triggers always interrupt and the stencil has no non-interrupting master for them.
  - `boundary-event-cancel-host`: a cancel boundary event attached to anything but a transaction sub-process.
  - Sequence flows across process/pool boundaries stay reported by `flow-crosses-container` (its message already says to use a message
    flow between pools).
- **Drawing advice (`Engine::bpmn_connection_guide`, app `connectors.rs` and the frame drawing)**: while a connector is pulled from a BPMN
  shape (the Connector tool or a connect arrow) or an end of an existing BPMN connector is dragged, the engine returns for every other
  shape on the page whether it is a legal target, what it would become and the reason when it is not. The app outlines legal targets in
  green, the refused target under the pointer in red, and the status bar says why a target is refused; releasing on a refused target
  draws nothing and changes nothing. A connector whose `BPMN_Type` row says `messageFlow`, `sequenceFlow`, `association` or
  `dataAssociation` keeps that kind when its end moves. A source that is not a BPMN stencil shape gets no advice (generic drawing is
  unchanged), and a non-BPMN target of a BPMN source is refused with a plain reason.

## The rules in short

| Connection | Allowed ends | Pool rule |
| --- | --- | --- |
| Sequence flow | Tasks, sub-processes, call activities, events and gateways; not into a start event or a boundary event, not out of an end event | Same pool, or a drawing with no pools (neither end in a pool); never across a pool boundary |
| Message flow | Pools, tasks, sub-processes, call activities and events (all event kinds); not gateways, lanes, data, annotations or groups | Different pools at both ends |
| Data association | Data object/store with a task, sub-process, call activity or event | Same pool, or neither end in a pool; not across a pool boundary |
| Association | Annotation or group with a flow node, data or another artifact | No pool restriction beyond the artifact rule |

These follow the BPMN 2.0 connection table reproduced in the Bizagi manual (only objects that can have message-flow ends are listed; Lane,
Gateway, Data Object, Group and Text Annotation cannot), the manual's rule that sequence flows never cross pools, and its notes on
boundary events (error, cancel and compensation boundaries always interrupt; cancel belongs to a transaction sub-process).

## Engine and app surface

- `layoutcraft-bpmn/src/connections.rs`: `EndpointKind`, `FlowKind`, `PoolRelation`, `connection` and `forced_connection` with unit tests
  for legal sequence/message/data/association pairs, start/boundary/end direction, pool relations and forced-kind connector ends.
- `layoutcraft-bpmn/src/check.rs`: new rules and unit tests with own XML models (valid and invalid message-flow ends, same pool, no pool,
  missing endpoint; boundary host scope, always-interrupting triggers, cancel host; event-based gateway with and without incoming flow).
- `layoutcraft-engine/src/bpmn_connections_engine.rs`: `Engine::bpmn_connection_guide(page, from, existing_connector)`; maps drawn shapes
  to stencil kinds and pool membership (smallest pool shape that holds the shape's centre, the same rule as the export). Changes nothing.
- `layoutcraft-app/src/connectors.rs` and `main.rs`: the guide cache while pulling, legal/refused outlines, status wording
  (`connectors.bpmn_not_allowed` in English, German and Spanish), refusal on release and on moving an existing connector end. The
  existing connection-point and preview behaviour is unchanged for non-BPMN shapes.

## Tests

- `cargo test -p layoutcraft-bpmn --offline`: connection rule tests and check rule tests.
- `cargo test -p layoutcraft-engine --test bpmn_connections --offline`: the drawn-shape guide (message, sequence, data association,
  association, pool, lane, boundary event, non-BPMN target, existing message-flow kind) and `check_bpmn` findings with the shape of each
  finding on a fully drawn two-pool sample.
- `cargo test -p layoutcraft-app --bin layoutcraft-app --offline`: `pulling_a_bpmn_connector_guides_to_legal_targets_and_refuses_an_illegal_one`
  (outlines, status reason, refused release creates nothing, legal message and sequence flows drawn).

## Limits of this step

- The advice applies while pulling a connector or moving a connector end; the quick-connect arrow that places a new shape from the Shapes
  panel is not filtered by these rules (the placed shape is chosen from the open stencil, not picked as a target).
- The checks are structural, in the same sense as the other Check Process rules; they do not make a model complete or executable.
- The window and drawing advice were not checked by eye in a release build, and nothing was compared with Bizagi Modeler or Visio.
- The app's connector inference in export is unchanged: a connector without a `BPMN_Type` row is still classified by its ends and pool
  membership, and Check Process reports an invalid message flow it produces. Drawing advice keeps new BPMN diagram connectors legal.
