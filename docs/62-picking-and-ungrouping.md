# Picking overlapping shapes, and ungrouping a picked part

Found with an SVG file brought in as editable shapes (`59-svg-shapes.md`): the logo stayed one unit after Ungroup, and the
small shapes under its large outlines could not be clicked.

## A picked part stands for its group in every arrange command

A group that has no geometry or text of its own (what the SVG import makes) is not drawn, so a click picks the member under the
pointer; a move or a delete of that member already acted on the whole group (`Engine::group_of_part`). The arrange commands
(group, ungroup, order, align, rotate, flip, shape operations) were given the member itself: Ungroup failed with "not a group of
shapes", and the order commands moved members inside the group. They now take the group, as a move does.

After Ungroup every freed shape stays selected, as the shapes a shape operation makes do, so that their frames show the group
came apart.

## A click picks what is painted under it

The desktop app picked the topmost shape whose frame held the pointer. Large outlines drawn last (the frame of a ring, a
flower over circles) then took every click inside their box. Now the topmost shape that paints within 3 screen pixels of the
pointer wins (`layoutcraft_render::shape_paints_at`: the fill, even-odd as drawn, and the line widened by that reach; the
shape's rotation is taken into account). A shape with a picture or text is still picked by its frame, and where no shape paints
under the pointer the topmost frame wins, as before (the inside of an unfilled box on an empty page still selects it).

The browser shell already picked by what is drawn: it asks the browser which drawn element is under the pointer.

## Recolouring one part of a stencil shape

A shape placed from a stencil (a server symbol: body, front, lights) is one group of painted parts. Visio's Format Shape colours the
whole shape; to colour one part the app has a **Parts** list in the inspector (`Engine::shape_parts_json`, MCP `shape_parts`): each
editable part has a colour and an Apply button, named for assistive technology ("Colour of Part 3, fill", "Apply the colour of Part 3,
fill"). Apply writes the colour on the page-level shape that holds that part's paint (`edit` op 10 on that id), so the other parts
and the other copies of the stencil shape keep their colours, and it is one undo step. The list appears when a shape has at least two
editable parts; tint parts (derived from the fill) and parts without a page-level shape are left out. Picking a part with Ctrl+click
inside the group is not built; the list does not need it.
