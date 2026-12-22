# Stencils that are ours to ship

Vendor stencils (Visio's own, Cisco, HPE and the rest) carry artwork we may not copy (`AGENTS.md` 16, 17): the product opens them
from the user's disk but ships none. To have shapes on board from the first start, the product needs its own.

## What we have (2026-12-15)

The app's built-in "Basic shapes" stencil is made from SVG files too (`stencils/src/basic`, 14 shapes and two line masters in the order of
`order.txt`): it was a table of polygons in Rust (`layoutcraft-vsdx/src/builtin.rs`), which only a rebuild of the program could change. Now a
shape is edited by changing its SVG (in any vector editor) and building the stencils again. Differences from the old table, all measured in
Visio on 2026-12-15 (drawing with the 16 masters dropped, opened in Visio: every shape and both lines draw as in the SVG): a master's top shape
is named `Path.n` and its corners scale with it (the old rounded rectangles kept their corner radius), and the document wave is a curve.

`stencils/src/<stencil>/<master name>.svg` are our own drawings: Flowchart (14), General (23), Network (14), UML (14), and the BPMN
stencil (`stencils/src/bpmn`, 139 masters, [72](72-bpmn.md)).
`cargo run --release --example build_stencils` turns each folder into a `.vssx` with the existing SVG-to-master path
(`Engine::stencil_add_svg`, `59-svg-shapes.md`; `57-stencil-writing.md`). Checked in Visio (own instance): the four files open without
a repair prompt and every master drops and draws like the SVG.

## Where more may come from, in the order we prefer

1. **Drawn by us.** Textbook symbols and plain pictograms. Safest; the cost is our time. Candidates: BPMN (events, gateways, tasks),
   ArchiMate-like layers, org chart boxes, electrical and pneumatic symbols redrawn from the published standards' *definitions* (IEC 60617,
   ISO 1219: a standard describes the symbol, we draw it ourselves), floor-plan furniture, basic cloud/service pictograms with no
   provider's logo.
2. **Permissively licensed icon sets**, only when the licence allows redistribution inside a product that is `MIT OR Apache-2.0`
   (`AGENTS.md` 20): MIT, ISC, Apache-2.0, CC0. Not allowed: GPL/LGPL/AGPL (also never read, rule 15), CC-BY-SA, CC-BY-NC, "free for
   personal use" and any set whose terms forbid shipping the shapes as a library. CC-BY needs the attribution kept in
   `THIRD-PARTY-NOTICES.txt` and in the stencil's name or description; prefer MIT/CC0 to avoid that. Each set goes in its own folder with
   its licence text, its source address, the version taken and the date, and a line in `THIRD-PARTY-NOTICES.txt`; icons are single-colour
   outlines, so they suit a diagram editor. A maintainer reads the licence of each set before it is added; an agent does not decide it.
3. **Community stencils** contributed as SVG with a statement that the contributor drew them and licenses them under the project's
   licence (a line in the pull request, recorded in the folder's README).

Never: traces or conversions of vendor stencils, logos and brand marks (cloud providers, network vendors), screenshots, "similar to X"
look-alikes made by looking at X, or AI-generated pictures that imitate a named product's artwork.

## What a source has to be

- One SVG per master, simple geometry (paths, polygons, ellipses, lines), solid fills or none, no text outlines, no filters or images: it
  becomes editable shapes, and anything left out is reported by the builder (`notes`).
- A size that suits a diagram (about 0.5 to 1.5 in at 96 px to the inch); connection points: a group `<g id="connection-points">` holding
  one `<circle cx cy r>` per point (the centre is the point, in the SVG's own units, inside the shape's box). The group is taken out before the
  SVG becomes shapes, so it draws nothing; a point more than 1% outside the box is left out with a note. Without the group the master keeps four
  points, the middles of its sides (right for a box, an ellipse or a diamond, wrong for a triangle or a slanted shape: the Triangle,
  Right triangle, Parallelogram, Trapezoid, Data and Manual input sources name the middles of their edges). More can be added in the stencil
  editor (`61-stencil-master-editing.md`). Code: `layoutcraft-engine/src/svg_points.rs`, used by `stencil_add_svg` (so the Shapes panel's
  "New stencil from SVG files" reads it too).
- A line in the folder's README for the provenance (who drew it, or set, licence, version).

## Next steps

- Done: the other built stencils are in the Shapes panel (More shapes > Built-in stencils; embedded like `Basic.vssx`, read only), and
  connection points come from the source (above). The browser build is the same app compiled to wasm, so it lists and opens them too
  ([71](71-browser-host.md)); `Engine::bundled_stencil_names` / `Engine::stencil_bundled` are the one path for both hosts.
- A check in CI that every source is an SVG the builder accepts without notes, and that each folder has its provenance line
  (`tests/stencil_sources.rs` checks the built files against their sources).
- More sets from the list above (BPMN and, since 2026-12-22, org chart boxes are built; next candidates: electrical and pneumatic symbols).

## Provenance guard

`cargo xtask provenance` refuses tracked Visio packages except under `fixtures/public/sources/`. `stencils/built/` is allowed (2026-12-16, a maintainer chose it): the files there are built from our own sources, `stencils/README.md` must carry the provenance statement, and the test `stencil_sources` fails when a file is not what its sources build.
