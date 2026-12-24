# 85. BPMN multi-page export, data inputs/outputs and event associations

Status: built 2026-12-24 in the BPMN implementation loop (BP-82). Scope, per-page export behaviour, the data and collaboration
drawing fixes, reference checking, tests and limits.

## What changed

- **Per-page export of a multi-page file.** A `.bpmn` file with several diagrams is imported as one page per diagram. `BpmnSource`
  now remembers which elements were drawn on **each** page instead of one union for all pages. `Engine::export_bpmn(page)` builds
  the model from the exported page's shapes and merges the opened file's content: elements drawn on other pages now count as not drawn
  on this page and are kept in the written model (as undrawn elements, without diagram shapes of the exported page), so exporting one
  page no longer loses another page's flow nodes. The written file has the exported page's diagram only; the model keeps every other
  process and element of the opened file. This is the documented per-page behaviour: there is not (yet) a single command that writes
  all pages as separate diagrams of one `.bpmn` file.
- **Hidden-element notes follow the diagram's own process.** When a diagram plane names a process directly (not a collaboration),
  the "the diagram does not show N elements of the process" note lists only that process's undrawn elements; it no longer reports
  another process's elements that are drawn on another page.
- **Data inputs/outputs are drawn.** Process `ioSpecification`, activity `ioSpecification` and event `dataInput`/`dataOutput`
  elements are indexed by id and drawn when the diagram has a shape for them, with the stencil's Data input/Data output masters.
  They are not flow nodes: export keeps source `ioSpecification` content as written and does not write them again as data object
  references. A data association connector between such a shape and an activity is written as the activity's input/output association
  with the connector's id, and the opened file's association details are merged back.
- **Event data associations are drawn and kept.** A diagram edge naming a `dataInputAssociation` or `dataOutputAssociation` of an event
  is drawn as a data association between the event and the external data object/store (source for an input, target for an output).
  The event's raw `io` elements are kept on export; the connector is not duplicated as an artifact association.
- **Reference checking knows kept elements.** The reader's dangling-reference check now counts every id written anywhere in the XML
  file (including raw kept `ioSpecification` data inputs/outputs, data associations and vendor content), so a diagram shape or edge
  that points at such an element is not reported as dangling after the file is written back.
- **MIWG runner tolerance.** The import note that a multi-page file was split onto its own pages is informational, not a loss; the
  `xtask bpmn-miwg` runner no longer counts it as a loss note.

## Tests and local reference run

- Own hand-written tests in `layoutcraft-engine/tests/bpmn_multipage.rs`: a two-process/two-diagram file exports either page with all
  six flow nodes kept in the written model and one diagram; a data sample with process and activity data inputs/outputs, two activity
  data associations and an event data association draws all three association connectors, writes the associations back, keeps the
  data input/output shapes in the diagram and does not duplicate them as flow nodes; the second generation reads with no dangling
  reference.
- `layoutcraft-engine/tests/bpmn_miwg.rs` (strict: no lost flow node, no new flow node, no dangling reference) now passes over the local
  reference set in `.cache/miwg-bpmn`.
- `cargo run --offline --profile test -p xtask -- bpmn-miwg` on 2026-12-24: **14 pass, 8 partial, 0 fail, 0 lost flow nodes** in all
  22 files; C.4.0 and C.5.0 now pass, C.10.0 lost no node and has one remaining note (the linked `Travel Planning.sdmn` file in the
  reference file was not read). The remaining partial files have one loss note each and no lost flow node; see [77](77-bpmn-miwg.md).
- Existing BPMN, documentation, performer and connection engine tests, the BPMN crate tests, the MCP suite and the app suite pass.

## Limits

- Per-page export keeps the other pages' elements in the model but writes only the exported page's diagram; a model-wide export with
  every page's diagram is not built. Edits or deletions made on another page are not reflected when exporting this page from an opened
  file (the source content of the other page is kept as it was opened).
- Linked `.bpmn` imports are read only when their files are beside or below the opened file; the local MIWG C.10.0 reference refers to
  a `.sdmn` file that is not present, so that note remains.
- The remaining partial MIWG files have loss notes (unsupported shapes or other file content), not lost flow nodes; they were not
  forced to pass.
- The new drawing was not checked by eye in a release build, and nothing was compared with Bizagi Modeler or Visio.
