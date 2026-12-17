# BPMN 2.0 fixtures (self-authored)

Small `.bpmn` files for the tests of `layoutcraft-bpmn` (`docs/72-bpmn.md`).

**Provenance:** written by hand for this project, from the element and attribute names of the BPMN 2.0 XML vocabulary. No file of another
tool, no sample or diagram of any other project and no vendor stencil is part of this folder. The extension vocabulary
`https://layoutcraft.invalid/fixture-extension` is invented here to test that unknown content is kept. Licence: MIT OR Apache-2.0, like the
rest of the repository.

- `order-process.bpmn`: two pools with a message flow, lanes, a message start event, a user task, an exclusive gateway with a default and a
  conditional flow, a looping service task with a non-interrupting timer boundary event, a terminate end event, a data object, a text annotation
  with an association, an extension element, and the diagram interchange (shapes in z-order, edges with waypoints, labels, a label style).
- `minimal-no-diagram.bpmn`: the default namespace, no ids on most attributes of the optional kind, and no diagram at all.

The independent reference set of the BPMN Model Interchange Working Group is **not** copied here (it is third-party work under CC BY 3.0);
`docs/72-bpmn.md` says how it is fetched for local checks.

`check-problems.bpmn` (2026-12-17) is written by hand for the tests of `layoutcraft-bpmn/src/check.rs`: two small processes, one with the faults the checks look for
(an end event with an outgoing flow, a boundary event without a trigger, a gateway with unconditioned ways out, an event-based gateway leading to a task, a
sequence flow between processes, a message flow inside one pool). No third-party file or figure is behind it.

`subprocess-no-diagram.bpmn` (2026-12-17) is written by hand for the tests of the automatic layout (a sub-process with content and no diagram). No third-party file is behind it.
