# 45 Containers: what was measured

Measured 2026-11-27 on a maintainer's machine through Visio's published automation interface (version 16.0, a hidden instance
of its own, nothing kept): containers dropped from the built-in container stencil around plain rectangles drawn for the
purpose. Only cell values and formulas read through that interface are recorded here. How files are read is in
[04](04-visio-import.md).

## What marks a container

A dropped container states `User.msvStructureType = "Container"` and `User.msvShapeCategories = "ContainerStyleDefaults"`,
and its settings in `User.msvSDContainer*` cells: margin (3 mm times the drop scale), resize (1, "as needed", on the one
dropped), locked (`FALSE`), and others for its look.

## Membership

Membership is in the `Relationships` cell of both ends:

| Shape | Formula |
| --- | --- |
| container | `SUM(DEPENDSON(1,<member>,<member>))`, the newest member first |
| member | `SUM(DEPENDSON(4,<container>))` |

A shape that lost its last container, or a container that lost its last member, keeps an empty term (`DEPENDSON(4)`,
`DEPENDSON(1)`). A shape that never belonged to one has no such formula.

| Operation (through automation) | Seen |
| --- | --- |
| Drop a container around two selected shapes | both become members; the container encloses them |
| Add an outside shape as a member, "expand as needed" | both cells updated; the container grows to enclose it |
| Remove that member | both cells updated; the size stays |
| Fit to contents | the container shrinks around its members |
| Delete a member | the container's term no longer names it |
| A member's position changed so that it sticks out (cell write; container set to resize as needed) | it is no longer a member; the container does not grow |
| Duplicate the container (shape or selection) | the members are duplicated with it; the copy and its members name each other; the originals are unchanged |
| Delete the container as a selection | its members are deleted with it |
| Delete the container as a single shape | the members stay, with `DEPENDSON(4)` |
| Disband | the container goes; the members stay, with `DEPENDSON(4)` |
| Container dropped around a container | the outer one lists the inner container and the inner one's members; each of those members names both (outer first) |

## What LayoutCraft does with it

A move (one shape or several) that takes a shape wholly into a container adds it, and one that takes a member from inside
to not wholly inside removes it, as part of the same undo step; locked containers are left alone. When the container is
set to resize as needed (`msvSDContainerResize`), a new member also makes the container grow: it takes the room its
margin and heading need for all its members and never gives any back, in the same undo step as the move. Not done: lists. The desktop app frames the container a drag would add to and says so in the
status bar. A container's right-click menu offers Select contents, Fit to contents, Container settings... and Disband
container (the container goes, its contents stay and stop being members). Fit to contents puts the frame round its
members: the container's own margin on every side, and the heading member's height on the side its edge names; the
members stay where they are, and the fit is one undo step. Container settings... shows the margin it leaves and whether
it grows as needed (`msvSDContainerResize`), each change one undo step, and a Styles... button for the drawing's styles.

Insert > Container puts a new container, in LayoutCraft's own plain look, behind the selected shapes: a margin of 3 mm, a
heading above (see Heading room below), `msvStructureType`, the margin, resize and lock cells, and membership on both ends. Reading it back in
LayoutCraft is tested. A container's right-click menu also locks and unlocks its membership (`msvSDContainerLocked`).

Checked by hand in Visio on 2026-11-29 by a maintainer, with a drawing LayoutCraft made (a container holding two of three
rectangles), all as expected:

| In the application | Seen |
| --- | --- |
| Open the file | no error or repair message |
| Select the container | the container tools tab appears in the ribbon |
| Drag the container | its two members move with it, the third shape stays |
| Select Contents from the container's menu | the two members only are selected |
| Drag the third shape in, then move the container | it moves along |
| Drag a member out, then move the container | it stays behind |

Not covered by this check: locking, disbanding, saving from Visio and reading the result back. Those were measured the
same day through the automation interface on a copy of that drawing:

| Operation | Seen |
| --- | --- |
| Read the written file | one container, both members, margin 0.1181 in (3 mm), unlocked, resize "as needed"; the third shape outside |
| Lock and unlock | the lock setting changes; membership unchanged |
| Fit to contents | the container becomes its members' box plus the margin on every side: the room LayoutCraft leaves above for the heading goes |
| Save in Visio, open in LayoutCraft | no notice; same shapes and members, unlocked; moving the container moves its members |
| Disband | the container goes; the members stay, with `DEPENDSON(4)` |

That showed a fault: after fitting, the heading had no room of its own.

### Heading room

Measured the same day (cell values through the automation interface, containers dropped from the built-in stencil and
copies of ours):

- Visio's container is a group; one member states `User.msvStructureType = "Heading"` and
  `User.msvSDContainerHeadingEdge`, the edge of the heading that faces the contents (`"Bottom"` for a heading at the top).
- Fit to contents keeps room equal to that member's height. With the heading style 0 or an empty edge cell it keeps none.
- Naming the wrong edge (`"Top"` for a heading at the top) made Fit to contents not return.

LayoutCraft therefore writes the container as a group with one such member, 0.3 in high along the top, with neither
geometry nor text (the title stays the container's own text). Resizing a container in LayoutCraft keeps the member's
height and its place at the top. Checked in Visio on a drawing written this way: it reads one container with both
members, and lock, fit to contents (the size stays, room included), save and disband work.

## Align, distribute, rotate and how far a member may overhang (2026-12-15)

Measured through the automation interface in a hidden instance of our own (version 16.0; two containers from the built-in stencil, one
around two shapes, one around one, and a free shape; page selections by `Selection.Align`, `Selection.Distribute`, `Selection.Rotate`):

| Operation | Seen |
| --- | --- |
| Align a container with another container or shape | only the container moves; its members stay where they are |
| Align a container and its members together | the members that are selected move too (to the container's edge when it is the reference); membership stays |
| Distribute containers and a shape | the container moves alone, as for Align; a member left behind stays put |
| A container that moved away from a member | that member is dropped from the container when its centre is outside it now; one whose centre is still inside stays |
| Move a member (`Selection.Move` or a cell write) toward the edge, 0.1 in at a time | it stays a member until its **centre** is outside the container (here 0.48 in overhanging: still a member; centre 0.08 in outside: not). The container does not grow |
| `Selection.Rotate` on a selection holding a container (alone, with a shape outside, with its members) | refused: "Shape protection, container, and/or layer properties prevent complete execution of this command"; a member alone turns |
| Write the container's `Angle` cell | the container turns and its size changes to enclose its members; the members stay (not reachable from the user interface) |

LayoutCraft follows this since the same day: a member leaves when its centre leaves (before it was "no longer wholly inside"),
Align and Distribute move a container alone and drop the members it left behind, and turning a selection with a container is
refused with a message. Joining by a move still needs the shape wholly inside (dragging in was not measurable through automation).

## Callouts and lists (2026-12-16)

Measured through the automation interface in a hidden instance of our own (version 16.0). Callouts: the built-in callout stencil (14 masters,
all with `User.msvStructureType` "Callout"), `Page.DropCallout(master, target)`. Lists: the built-in legend stencil (masters "Inner list" and
"Outer list", `msvStructureType` "List", and the "Text item" master), `Page.DropIntoList(master, list, index)`. Both stencils are Visio's; only what
was measured is recorded here, no geometry.

### Callouts

| Action | Seen |
| --- | --- |
| `DropCallout` on a 1 x 1 in target at (5..6, 5..6) | the callout (0.984 x 0.315 in, Text Callout) sits with its left edge 0.554 in right of the target's left edge and its bottom edge 0.252 in above the target's top; the second callout on a target at another place has the same offset from that target. Word Balloon (left edge 0.905 in right of the target's left edge, bottom edge 0.763 in above the target's bottom) and Price Tag (1.256 right, bottom 0.55 above the target's bottom) land elsewhere, so the offset is per master |
| How the two are tied | no `Connect` row. The callout's `Relationships` cell is `SUM(DEPENDSON(6,Sheet.<target>!SheetRef()))`; the target's is `SUM(DEPENDSON(3,Sheet.<callout>!SheetRef(),...))` (type 3 lists its callouts, 6 names its target). A callout has user cells `msvStructureType="Callout"` and `msvSDTargetIntersection=PNT(x,y)`, and a control point `Association` (its tail) |
| Move the target alone (`Selection.Move`, or a `PinX` write) | the callout **stays**; only its tail (control `Association`) follows the target, so the leader stretches |
| Move the callout alone | it moves; its tail still points at the target (control and `msvSDTargetIntersection` recomputed), and the callout is still attached |
| Move target and callout together | both move, tail unchanged |
| Widen, or turn by 90 degrees, the target | the callout stays; the tail's point is not changed |
| Delete the target | the callouts **stay** as shapes (two callouts left, still marked as callouts) |
| Two callouts on one target | `CalloutsAssociated` of the target lists both; the target's `Relationships` lists both |
| `Selection.Duplicate` of the target alone | its callouts are duplicated with it (callouts on the page went from 2 to 4) and attach to the duplicate |
| `Selection.Duplicate` of a callout alone | a second callout, also attached to the same target |
| Copy and paste of target and one callout | the copy of the target has the copy of that callout only (the other callout of the target stayed behind) |
| `Page.Drop` of a callout master | an ordinary shape with `IsCallout` true and no target |

So a callout is a shape attached to a target by relationship cells, not a child of it: the target's position does not drag it along through
automation (the application's drag was not measured; as for containers, automation and the application may differ).

### How LayoutCraft does it (2026-12-16)

- `layoutcraft-vsdx::callouts` reads the links from either end's `Relationships` formula and computes the tail: the control `Association` sits on
  the target's centre and `msvSDTargetIntersection` where the line from the target's centre to the callout's centre leaves the target's box, both
  in the callout's own coordinates (origin at its bottom left). Both rules reproduce the measured numbers (1 x 1 in target: control (-0.054, -0.752),
  leaving point (0.246, -0.252); the same after the callout was moved). The box of the target is its frame, not its outline.
- `Engine::callout_attach` / `callout_detach` / `callouts_json`: attach writes both terms and the tail, one undo step; a callout has one target.
  After a move, resize, turn, flip, align, distribute or reset of a callout or its target, `settle_callouts` rewrites the tail of every callout
  concerned in the same undo step; the callout itself stays where it is. A turned callout keeps its tail as it was (its own coordinates are turned).
- Deleting a target leaves its callouts (the delete already takes the references out). Pasting keeps a link only among the pasted shapes.
- Not done: Visio keeps cached geometry rows with the leader's end point and does not recalculate on load, so a tail drawn by a shape's master
  geometry is stale in Visio until the shape is edited there (our own drawing recalculates). Duplicating a target does not duplicate its
  callouts (Visio does). A choice of outline (rounded, box, oval; `Engine::callout_add_outlined`, MCP `add_callout` `shape`, shape menu **Add box callout** / **Add oval callout**) exists since
  2026-12-22; no callout masters in a stencil yet (the desktop app has **Add callout** in the shape menu and on the Insert tab).
- MCP (2026-12-16): `list_callouts`, `add_callout` (draws a plain rectangle with the text 0.554 in right of the target's left edge and 0.252 in above its top, the measured offsets, and attaches it), `attach_callout`, `detach_callout`; the tool list has 89 tools. The shape drawn is our own rectangle, not a Visio callout shape: it has no speech-bubble outline, only the tail.

### Lists

| Action | Seen |
| --- | --- |
| Drop the "Inner list" master (0.984 x 0.236 in) | an empty list; `GetListMembers` is empty. Direction `User.msvSDListDirection` 2 (top to bottom), spacing `msvSDListSpacing` 1.5 mm, margin 0 |
| `DropIntoList(item, list, 1)` for the first item | the list shrinks to the item's size (0.472 x 0.189 in) and keeps its top left corner |
| More items at the end | each goes below the last with the 1.5 mm (0.059 in) gap; the list grows downward to hold all (3 items: 0.472 x 0.685 in) and keeps its top |
| `DropIntoList` at index 1 of three | the new item is first, the others move down one place; the list grows by one item and a gap |
| Direction 0, 1, 2, 3 (set before the items) | left to right, right to left, top to bottom, bottom to top; the list is anchored where the first item is, and items follow in that direction with the same gap |
| Relationships | the list: `SUM(DEPENDSON(2, item, item, ...))` in list order (the same type 2 a container uses); each item: `SUM(DEPENDSON(5, list))` (type 5, not the 1 of container members) |
| Delete an item in the middle (`Shape.Delete`) | the items after it do **not** close up and the list does not shrink (through automation) |
| Move an item out of the list (`Selection.Move`) | the list and the other items stay as they were; the item is no longer a member |
| Write the list's `Width` | every member leaves the list (members 3 to 0), the list is resized, the items stay where they were. A container does not do this on a resize |
| Move the list alone | the list moves, the items stay and are no longer members (as for a container moved alone) |
| Move list and items together | all move; membership is not restored once lost |
| Write an item's `Width` | refused: "Cell is guarded" (an item of a vertical list takes the width Visio gives it) |

### How LayoutCraft does it: lists (2026-12-16)

- `layoutcraft-vsdx::containers::create_list` writes a list shape (our own plain box, `User.msvStructureType` "List", `msvSDListDirection`,
  `msvSDListSpacing` 1.5 mm, margin 0) whose `Relationships` holds the items in term 2 and gives each item term 5 naming the list, as measured. The
  reader already marked such shapes as lists.
- `Engine::list_create(page, ids, direction)` (0 right, 1 left, 2 down, 3 up) lays the items out as measured: the first stays, each next follows with
  the 1.5 mm gap, items are lined up on the first one's left edge (vertical) or top edge (horizontal), the list is the box round them with no margin.
  One undo step. MCP: `create_list` (tool 90).
- Adding an item at an index to an existing list exists since 2026-12-21 (PR #354): `Engine::list_add_item(page, list, item, index)` and MCP
  `add_list_item`; the items take their places again from the list's corner in its direction (measured `DropIntoList`: the new item is at the
  index, the others move on one place, the list grows by the item and a gap), and the list and item name each other. One undo step. The desktop
  app has **Add to list** in the right-click menu when exactly one list and at least one other shape are selected
  (`Engine::list_add_items`: all join at the end as one undo step, or none). Not built:
  closing up after a delete, growing the list when an item changes, the guarded width of an item, adding by drag or at a chosen place on the desktop, and the swimlane
  measurement.

Not established: the application's own drag of an item into or within a list (reordering), what the application does on deleting an item, a
horizontal list's treatment of items of unequal height, and swimlanes.

## Tables (2026-12-16)

Visio has no table object of its own. Its Chart stencil (`CHART_U.VSSX`, listed through automation in a hidden instance of our own) has the masters
"Grid", "Row header", "Column header" and "Feature comparison" among bar and pie charts, and nothing named table; the Basic stencil has only plain shapes.
A table in a Visio drawing is therefore ordinary shapes. LayoutCraft draws a table the same way: `Engine::table_create` (MCP `create_table`) draws
rows x columns rectangles, one per cell, each with its text, a pale bold first row when asked, and groups them, in one undo step. A file with such a
table opens in Visio as a group of rectangles that can be edited there.

Not built: add or delete a row or column, merge cells, drag a boundary, banded styling, and keeping the cells' sizes in step
when one is resized (every cell is its own shape).

## Not established

- Moving through automation: moving a selection that holds only the container (a page selection or the window's selection) did **not** move the
  members through automation, and they stopped being members. Selecting container and members together moved all and kept the
  membership. Dragging a container in the application is documented to take its contents along (source S20 of
  [43](43-ui-parity.md)), and the hand check above showed that; automation did not.
- Automation moves added no member, unlike dragging in the application.
- Copy and paste: pasting after copying a selection of only the container through automation gave one shape whose term held
  unresolved references. What the application's own copy does was not measured.
- Swimlanes; the application's drag of callouts and list items (see the section above for the automation measurements).

## The Callouts stencil (2026-12-22)

The built-in **Callouts** stencil holds ten callout shapes of our own (`stencils/README.md`). Dropping one onto a shape places it above
and to the right of that shape, as **Add callout** does, and attaches it, in one undo step; with several shapes under the point the
smallest wins, and shapes inside a group, containers and lists are not targets. Dropped beside every shape it is an ordinary shape. The rule is in
`Engine::stencil_drop`, so the app, the browser build and MCP behave the same. Test `layoutcraft-engine/tests/callout_stencil.rs`.
The masters do not carry `msvStructureType` "Callout", and nothing was checked in Visio.

