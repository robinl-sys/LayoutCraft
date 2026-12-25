# 76. Regression write-ups

One dated note per non-obvious regression or near miss, written a short time after it is found or while it is still open when the
cause matters. It records what must not come back and which check would catch it; it is not a bug tracker. Link the entry from
the feature note it concerns (`docs/66-connector-reroute.md` and the like) and from the relevant gap row in `docs/07-known-gaps.md`.
Security problems still go to the private channel in `SECURITY.md`, never in a public note.

Each entry has:

- **Symptom**: what a person sees or what the check reports.
- **Cause**: the mechanism, not only the file name, and what was believed before.
- **Fix or current state**: what changed, or why the gap is deliberately still open.
- **The check that would catch it**: the test, conformance sweep or guard, and what still needs a maintainer or a machine.
- **Cross-repository sync points**: for example a `craft-libs` revision move (`cargo xtask craft-libs --online`) or a change in
  the ArtCraft practices we follow (`cargo xtask artcraft --online`).

## Connector routing around other shapes stays off by default (2026-12-21)

`avoid_shapes`, todo T3-01 (`docs/66-connector-reroute.md`).

- **Symptom.** A connector that is rerouted after a shape moves can run through an unrelated shape in its way. People coming
  from other diagram editors expect the line to go round obstacles, and the setting that does this exists but is off.
- **Cause.** The router can avoid obstacles (`GroupEditor::set_avoid_shapes`, `Engine::avoid_shapes` / `set_avoid_shapes`), and
  the option, the Snap and Attach window and MCP `set_avoid_shapes` expose it. It was kept off because the conformance sweeps
  against recorded Visio routes (`route_sweep`, private corpus) have not been run with it on. It is also a session setting: not
  saved in the drawing, not an undo step, and a connector added with `add_connector` takes the plain route until the next
  reroute. A straight route is never changed, on purpose.
- **Current state.** Off by default, as documented in `docs/66-connector-reroute.md` and the gap row in `docs/07-known-gaps.md`.
  This is not a finished feature disguised as one: the option says it routes around shapes, and it does so only for reroutes
  while it is on.
- **Check that would catch it.** `layoutcraft-engine/tests/avoid_shapes.rs` (a bent route goes through a shape with the setting off
  and round it with it on; a straight route is untouched). The default must not change without the private `route_sweep`
  conformance gate with `avoid_shapes` on, run by a maintainer on a machine with the Visio recordings. The checklist findings
  note keeps the routing row "Partly" until then.
- **Cross-repository sync points.** None for this entry; before a release `docs/68-release-checklist.md` still asks for
  `cargo xtask craft-libs --online` and `cargo xtask artcraft --online` so that libraries and repository practices have not moved
  unnoticed.
- **Links.** [66 Connector rerouting](66-connector-reroute.md), [07 Known gaps](07-known-gaps.md) (section 5).

## 2026-12-24: a connector with a loose end could be clicked only near its ends

- **Symptom.** A connector with one end on nothing shows two right-angle turns, but a click or hover on most of that line does
  nothing.
- **Cause.** A loose-ended connector is stored as a straight line and turned at right angles only when the scene draws it. The app
  picked connectors, and drew their selection outline, from the stored route. It was believed that the two were the same line.
- **Fix or current state.** The app takes the line from the scene (`drawn_connector_line`) for picking, the selection outline and
  the new hover mark. Since later on 2026-12-24 the engine stores the right-angle route
  itself (`loose_route` in `layoutcraft-vsdx`), so the two agree for connectors written now; files saved earlier keep the
  straight geometry, which the app still handles through the drawn line.
- **Check that would catch it.** `a_connector_with_a_loose_end_is_marked_and_picked_along_the_line_it_is_drawn_as` in
  `layoutcraft-app`.
- **Cross-repository sync points.** None.

## 2026-12-24: changing the shape of a BPMN element lost its BPMN id and Shape Data

- **Symptom.** After a BPMN-aware transform (for example a user task to a service task) the element exported as `Shape_<new shape id>` instead of its BPMN id, and its shape data (id, type, documentation, attributes) disappeared.
- **Cause.** BPMN stencil instances are group shapes: `writer::apply_data_edit` inserts a new `Property` section before the closing `</Shape>`, which is after the child `<Shapes>` block. `replace::scan_own` only scanned the part of the shape before `<Shapes>`, so the old Shape Data section was not carried to the new master instance. Shape Data on plain shapes (the probe case) sat before `<Shapes>` and hid the bug.
- **Fix or current state.** `replace.rs` scans both the part before `<Shapes>` and the outer shape's own tail after `</Shapes>`, so own `Property`, `User` and other kept sections there survive a master replacement.
- **Check that would catch it.** `task_subprocess_call_activity_and_loop_transforms_keep_data_and_are_one_undo_step` and the other tests in `layoutcraft-engine/tests/bpmn_properties.rs` check that the BPMN id, exported model element and outgoing flow stay after a transform; `layoutcraft-vsdx`'s replace tests cover plain shapes.
- **Cross-repository sync points.** None.
- **Links.** [82 BPMN properties](82-bpmn-properties.md).

## 2026-12-25: a BPMN data object collection lost its isCollection flag on export

- **Symptom.** A data object mapped from Visio BPMN `BpmnCollection=1` (or selected as a collection master) exported as `<bpmn:dataObject>` without `isCollection="true"`, so re-importing showed a plain data object.
- **Cause.** The page model kept `Spec::Data { collection: true }`, and the import read `object.common.attr("isCollection")`, but the BPMN export built the `DataObject`/`DataObjectReference` pair with an empty `Common` and never wrote the attribute.
- **Fix or current state.** `export_bpmn` sets `isCollection="true"` on the `dataObject` when the page spec is a collection; XPDL export uses the same model and keeps it.
- **Check that would catch it.** `visio_bpmn_shape_data_is_mapped_to_bpmn_shapes_and_connectors_in_one_undo_step` in `layoutcraft-engine/tests/visio_bpmn.rs` maps a collection data object, exports and reads it back; `xpdl_export` covers the XPDL model.
- **Cross-repository sync points.** None.
- **Links.** [91 Visio BPMN-stencil mapping](91-visio-bpmn-mapping.md).

## 2026-12-24: the Comments pane snapped back when dragged narrower

- **Symptom.** Dragging the left edge of the Comments pane to make it narrower snaps back to a width set by the action buttons and
  text boxes, so the pane cannot be reduced past them.
- **Cause.** The pane laid its five buttons (`Reply`, `Edit comment`, `Delete comment`, `Resolve thread`, `Edit author`), its
  comment headings and its save/cancel rows out with non-wrapping rows (`ui.horizontal`), and the comment, reply and name text boxes
  asked for fixed widths (360, 400 and 180 pixels). The panel's content therefore had a minimum width larger than the width chosen
  by dragging, and egui's resizable side panel restored that minimum.
- **Fix or current state.** Those rows use `horizontal_wrapped`, the headings and the new-comment target label wrap, the text boxes
  take `ui.available_width()` clamped to their former maximum widths, and the panel declares a 180 pixel minimum.
- **Check that would catch it.** `comments_pane_wraps_its_controls_and_can_be_narrowed_without_snapping_back` in `layoutcraft-app`:
  it adds a comment, drags the pane edge to a 200 pixel pane, and checks the heading stays there over several frames while the
  action buttons take more rows and all stay inside the pane.
- **Cross-repository sync points.** None.
- **Links.** [48 Features](48-features.md) (review comments).
