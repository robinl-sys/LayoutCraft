# LayoutCraft's own stencils

The sources of the stencils that ship with LayoutCraft: one folder for each stencil, one SVG file for each master (the file name is
the master's name). Nothing in here is copied, traced or converted from a vendor's stencil or icon set (`AGENTS.md` rules 16 and 21).

**Provenance.** Every file under `stencils/src/` was drawn for this project, as plain geometry (polygons, rectangles, ellipses, paths
with a black 1.5 px outline and a white or black fill), written by Claude Code (Claude Sonnet 5.5) at the maintainers' request on
2026-12-15 and reviewed by the maintainers. The shapes are the textbook forms of flowchart, UML and general diagram symbols and
generic pictograms (a server is a stack of boxes, a cloud is a cloud); they follow no product's artwork. They are licensed under
`MIT OR Apache-2.0` like the rest of the repository.

**BPMN (2026-12-17).** `stencils/src/bpmn` (153 masters since 2026-12-23, when the compensation activities were added: events with their signs, gateways, typed and repeating activities, sub-processes, data, annotation, group, pools and lanes) is written by `tools/make-bpmn-stencil-sources.py` from plain geometry (circles, polygons, rectangles, lines), by Claude Code (Claude Sonnet 5.5) at the maintainers' request, from the textbook description of the notation. Nothing is traced or copied from any tool's artwork or from the figures of the specification. The master names are the contract with `layoutcraft-bpmn/src/notation.rs` (a test compares the two). Built as `BPMN.vssx`; licence `MIT OR Apache-2.0`.

**Callouts (2026-12-22).** `stencils/src/callouts` (10 masters: Box, Rounded, Oval, Pill, Cloud, Note, Burst, Banner, Cut corner
and Side bar callout) are original outlines written by hand as SVG for this repository by an AI agent at the maintainers' request;
nothing is traced or copied from any product. Built as `Callouts.vssx`; licence `MIT OR Apache-2.0`. Not opened in Visio.

**Org chart (2026-12-22).** `stencils/src/org chart` (10 masters: Executive, Manager, Position, Assistant, Staff with picture,
Consultant, Team, Department, Vacancy, Committee) is plain geometry (rectangles, polygons, lines, a circle) written by Claude Code (Claude Sonnet 5.6) at the
maintainers' request; nothing is traced or copied from any product. Built as `Org chart.vssx`; licence `MIT OR Apache-2.0`.

**Build.** From `rust/`:

```sh
cargo run --release --example build_stencils -p layoutcraft-engine -- ../stencils/src ../stencils/built
```

writes `Basic.vssx`, `Callouts.vssx`, `Flowchart.vssx`, `General.vssx`, `Network.vssx`, `Org chart.vssx` and `UML.vssx` to `stencils/built/`, which is committed: a test
(`stencil_sources`) fails when a file is not what its sources build. `Basic.vssx` is the app's built-in "Basic shapes" stencil, embedded by
`layoutcraft-vsdx` (`builtin.rs`); its masters keep the order of `stencils/src/basic/order.txt`, where `@line` and `@arrow-line` mark the two
one-dimensional line masters that code makes (an SVG cannot say "a line with ends"). The others open in LayoutCraft and in Visio (checked on 2026-12-15: no repair prompt, every master drops; a line master dropped straight from a stencil file in Visio comes as a routed connector, in a drawing it is the plain line). Adding a shape is adding an SVG file; see
`docs/62-open-stencils.md` for what a source must be and where more material may come from.
