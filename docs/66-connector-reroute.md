# Connector rerouting: what Visio does, and a way to do better

Measured 2026-12-16 through the automation interface in a hidden instance of our own (version 16.0), one probe at a time. A dynamic connector
(`Application.ConnectorToolDataObject`) glued to two rectangles with `GlueTo`; the route read back as the connector's Geometry vertices turned
into page coordinates (`Shape.XYToPage`). The cell is `ConFixedCode` of the Shape Layout section. Microsoft documents its values as 0 free,
1 as needed, 2 never, 3 on crossover, 4 to 6 reserved
([ConFixedCode](https://learn.microsoft.com/en-us/office/client-developer/visio/confixedcode-cell-shape-layout-section)).

## Why this note exists

Users complain that connectors "have a will of their own" (Microsoft Q&A: every new connector defaults to free rerouting and the user changes two
settings on each one; Visio Guy forum: adding a connection reroutes the others, a flip scrambles them; Office-Forums: no global "never
reroute"). The claim that a placed connector cannot be adjusted is **not** right: Visio lets you drag a segment, has Format > Behavior >
Connector > Reroute and "Reset Connector". What is true is that the control is per connector, hidden, defaults to automatic, and (below) loses
manual work silently.

## Measured

| Setting (`ConFixedCode`) | Shape moves, glue sides still fit | A glued shape moves so the old exit sides no longer fit | A vertex written by formula |
| --- | --- | --- | --- |
| a new dynamic connector | 6 (not one of the documented values) | the route is computed again from the router (moving B by (4, 4): the route became three vertices) | the write is **discarded** the moment Visio lays the route out again: the vertex stayed where the router had it |
| 6 free, set to 0 or 4 | Visio writes 6 back | as 6 | as 6 |
| 1 as needed | the stored route keeps its shape: the end vertex slides with the shape, the legs stay | rerouted, and the cell reads **6** afterwards | not measured |
| 2 never | as 1 | **not rerouted**: the route keeps its shape, and the end stays on the connection point it was glued to even when that puts the line through the shape (A moved to the right of B: the end stayed on B's left side) | kept, and kept through later moves (the edited vertex stayed at its x while B moved by (0, -0.5) and (4, 4)) |
| 3 on crossover | as 1 | rerouted, and the cell reads **6** afterwards | not measured |

More: drawing a shape across a connector did not reroute it for 6, 2 or 3, and turned a connector set to 1 back to 6. Drawing or moving an
obstacle never made Visio route round it **while the connector was not routed again** (see "Third shapes" below for what happens when it is).

So, in practice: "never" (2) is the only setting that keeps manual work for good, and it also gives up all repair (a line through a shape).
"As needed" and "on crossover" keep it only until Visio decides to reroute once, then silently go back to free. Free throws a hand edit away.

## What LayoutCraft does today

`groupedit.rs` keeps the stored route of a connector with `ConFixedCode` 2 or 3 when its ends move (the ends follow, the points next to them
slide: `keep_stored_route`), and routes every other connector with its own router (`router.rs`). The desktop app can edit a connector's points
(`edit_points`, `MoveVertex`, `InsertVertex`, `DeleteVertex`); nothing tells the user whether the route is automatic, and an edit on an automatic
connector is undone by the next reroute, as in Visio. The value 1 is treated as automatic, which the measurement says is wrong while the stored
route still fits (it slides like 2 and 3).

## A way to improve on it

The aim: a connector is either **automatic** or **pinned**, the user can see which, and nothing ever flips it behind their back.

1. **Two states, shown.** Automatic (the router draws it) and Pinned (the user's route is kept). A pinned connector has a small marker on
   its middle handle and the status bar says "route kept; Reset route to let LayoutCraft route it". Writing a pinned route into a file uses
   `ConFixedCode` 2, so Visio keeps it too; reading maps 2 and 3 to pinned and 0, 1, 4, 5, 6 to automatic.
2. **A manual edit pins at once.** Dragging a segment, moving a vertex, adding or deleting a point sets the state to pinned in the same undo
   step. The user never has to find a dialog, and the edit cannot be thrown away by the next shape move (the Visio default for free connectors).
3. **Constraints instead of all-or-nothing.** Store what the user fixed, not only the final polyline: for an orthogonal route, which
   segments are pinned and at which coordinate (kept in user cells of the connector, `User.lcPinned`, ignored by Visio). When an end moves
   the router recomputes only the free part between pinned segments (fixed-segment routing, as in constraint routers), so a user-placed
   corridor survives a move and the ends still reach their shapes.
4. **Repair only what is broken.** Visio's "never" lets an end stay on a side that now faces away from the other shape, drawing through
   the shape. For a pinned connector LayoutCraft keeps the pinned segments and replaces only the end leg whose exit direction became
   impossible (nearest valid side), and says so once ("one end was moved to the shape's left side"); it does not touch the rest.
5. **Explicit, reversible, bulk.** "Reset route" (back to automatic, one undo step), "Pin routes" and "Route automatically" for a selection
   or the page, and a setting "new connectors: automatic / pinned after I edit them" (default: pinned after an edit).
6. **Lane tidying, optional.** Parallel pinned connectors in one corridor are spread evenly (the same gap) and bundled ends are ordered so they
   do not cross, the other frequent complaint about automatic routing.

### Smallest first slice

1. Engine: `connector_route_mode(page, id)` and a setter (automatic ↔ pinned) mapped to `ConFixedCode` 6 ↔ 2, in one undo step; the follow
   rule treats 1 like 2 and 3 while the stored route fits (measured).
2. Every point edit of a connector (`edit_points`, the app's handle drag) pins it.
3. `Reset route` and the marker in the app.
4. Then constraints (3) and end-leg repair (4), each with a measurement against Visio first where Visio is the reference.

Not measured: the application's own drag of a segment (does it set 3? the support text says so), what "as needed" does besides the cases above,
connector splitting, jump lines, and curved or straight connectors (`ConLineRouteExt`).

## Built: first slice (2026-12-16)

- `Engine::connector_route_pinned` / `set_connector_route_pinned`: pinned is `ConFixedCode` 2 or 3 on reading, 2 on writing; automatic is 6, and
  resetting routes the connector again at once. One undo step each.
- `Engine::connector_move_segment` (with `layoutcraft-vsdx::routeedit::move_segment`): a horizontal or vertical segment of a glued connector's
  route moves sideways and the route stays at right angles; a segment at an end leaves its shape by a short stub (0.2 in) first, the ends never
  move. It pins the connector. A move of a glued shape then keeps the corridor and only what touches the moved end follows.
- A point edit of a connector (page ops 27 to 29, 34) pins it too; glued connectors have no edit points there, so the segment move is how a glued
  route is changed by hand.
- Reading: the follow rule keeps the stored route for `ConFixedCode` 1, 2 and 3 (1 was automatic before; measured above to slide like 2 and 3 while the
  glue sides still fit).
- Desktop: a right click on a connector's line selects it, and its menu offers "Keep this route" or "Route automatically".
- Desktop, second step: the selected connector shows a handle in the middle of each horizontal or vertical segment of a route with a corner; dragging
  it moves the segment sideways (preview while dragging, one undo step on release, the connector is pinned). A pinned connector shows the words
  "Route kept" next to its start (a word, not a colour). Not reachable by keyboard yet: the menu entries are, the segment move is not.
- Bulk: `Engine::set_connectors_route_pinned(page, ids, pinned)` (no ids: every connector of the page; shapes that are not connectors are passed over;
  one undo step, none when nothing changes). Desktop: the right-click menu of a selection of several shapes ("Keep the routes of the selected
  connectors", "Route the selected connectors automatically") and of the empty page ("Keep all routes", "Route all connectors automatically").
- MCP: `set_connector_route` (mode keep or auto, optional ids, no ids = the page) and `move_connector_segment` (id, segment, offset in inches); the
  tool list now has 75 tools.
- Setting: "Keep a route I edit" (the empty-page right-click menu; `Engine::pin_edited_routes` / `set_pin_edited_routes`, on by default, kept for the
  session only like the snap settings). Off: a segment move or point edit is written but the connector stays automatic, so the router may make its
  route again at the next move (Visio's default). No separate app test for the check box; the engine test covers the behaviour.
- Not built, and not started overnight on purpose: constraint routing between pinned segments (a route that keeps the segments the user moved
  and routes only the legs between them) and repair of one end leg. Both need a router that takes fixed segments as input and a Visio measurement
  of what a rerouted connector does with a pinned middle; neither is a small change. They are the next slices, after the first four have been tried by hand.

## Third shapes: does the router keep clear of them? (measured 2026-12-16)

Same method (hidden instance of our own, 16.0, one probe at a time, `ShapeRouteStyle` right angle, point glue from the right side of A to the left
side of B, rectangles 2 x 1 in, route read from the connector's Geometry rows). Probe script kept outside the repository (scratch).

| Case | Route (page inches) | Reading |
| --- | --- | --- |
| B level with A, a 2 x 2 in shape between | straight line through the shape | a route without a bend ignores third shapes |
| B level with A, B moved up 0.3 in, shape between | bends round the shape: legs 0.15 in outside its left edge and above its top | with a bend, a third shape is an obstacle |
| B 3 in higher, no third shape | one stub, a vertical, then across | the base route |
| B 3 in higher, a 2 x 5 in shape on the long horizontal | goes left of the shape (0.15 in clear), over its top (0.15 in clear), down to B's side | clearance is the stub, 3.75 mm, the same as for the glued shapes |
| the same, two tall shapes side by side | round both, over their common top, 0.15 in clear | the box of all of them counts |
| the same, the shape has `ShapePermeableX` and `Y` true | as without the shape | permeable shapes are no obstacle |
| the shape is a group of two with a gap between its members | round the group's whole box | a group is one obstacle |
| a plain line shape across the route | as without the line | one-dimensional shapes are no obstacle |
| another connector across the route | the route crosses it, with a line jump | connectors are not obstacles |
| an obstacle that only touches the first leg's side but not the route | unchanged | only what is in the way matters |
| the obstacle moved onto the stored route afterwards (connector free, `ConFixedCode` 6) | the route was laid out again, round the shape | with the free setting a move of a third shape reroutes the connector (the earlier note, which says it does not, was about shapes that are not in the way) |

Not measured: containers (Visio's container shapes; we leave them out as obstacles), shapes locked or hidden by layers, text blocks, and a pinned
connector (`ConFixedCode` 2 keeps its route, as above).

### Built: `avoid_shapes` (off by default)

- `GroupEditor::set_avoid_shapes` and `Engine::avoid_shapes` / `set_avoid_shapes`. When on, a route computed by a reroute (a move or resize of a glued
  shape, `reroute_connectors`, the preview of a drag) keeps 0.15 in clear of the boxes of the other shapes at the top of the page: not connectors,
  not shapes that are permeable in both directions, not containers, not shapes that hold one of the two end shapes, not shapes without a size; a
  group counts as one box. A route that is a straight line is not changed (measured above).
- The router (`router.rs`, `route_between_shapes_round`) takes the extra boxes as obstacles in its search; the cost is still length plus one unit per
  bend, so the cheapest way round is taken, and when no way round exists it falls back to the plain route.
- Tests: `layoutcraft-engine/tests/avoid_shapes.rs` (a bent route goes through a shape with the setting off and round it with the setting on; a
  straight route is not touched).
- **Off by default** because the conformance sweeps against recorded Visio routes (`cargo test` with the private corpus, `route_sweep`) have not been run
  with it on; a maintainer runs that gate before the default is changed.
- Switch: File > Options > This drawing and the Snap and Attach window (Alt+F9), "Route connectors around other shapes", and MCP
  `set_avoid_shapes` (`avoid` true or false, for the session; not saved in the drawing); it does not add an undo step. The default stays off
  until the conformance gate is run.
- Not built: a connector added with `add_connector` is drawn with the plain route and goes round shapes only at the next reroute; the cases
  listed under "Not measured".
- Regression note: [76 Regressions](76-regressions.md#connector-routing-around-other-shapes-stays-off-by-default-2026-12-21).

## Line jump settings (todo T4-10)

2026-12-17. The page's line jump cells (`LineJumpCode`, `LineJumpStyle`, `LineJumpFactorX`, `LineJumpFactorY`) were read and used by the router, but
nothing could change them. `Engine::line_jump` reads and `Engine::set_line_jump` writes them (`pageops::set_line_jump`; code 0 to 7, style 0 to 8, factor
0.1 to 10) and then gives every straight connector its hops again with the same rule the router uses (`GroupEditor::rehop_connectors`): the paths stay,
only the hop rows change; ONE undo step. The desktop app shows all four choices in Page setup: Line jumps (which crossing lines hop), Line jump style (the
shape of the hop), Line jump width and Line jump height (size factors 0.1 to 10; a drag applies once when it is let go, not once per pointer move), each
applied at once as one undo step; the MCP tool `set_line_jumps` (tool 95) reads and sets all four values.
The hop shapes and the codes were measured earlier (`linejump-styles.vsdx`, `linejump-codes.vsdx` probes, see `groupedit.rs`); this step did not measure
anything new in Visio. Tests: `layoutcraft-engine/tests/line_jump.rs`, app `page_setup_offers_the_line_jump_choices_named_for_assistive_technology`
(labels for assistive technology and dragging the width changes the page's factor in one undo step).
Not built: a per-connector override.

