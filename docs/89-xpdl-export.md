# 89. XPDL 2.2 export

Status: plain XPDL 2.2 export writer built 2026-12-25 in the BPMN implementation loop (BP-62 writer slice):
`layoutcraft_bpmn::xpdl::write_xpdl` (`rust/layoutcraft-bpmn/src/xpdl.rs`), `Engine::export_xpdl(page)`, the desktop Export pane
and MCP `export` format `xpdl`. It is the reverse of the read-only import in [87-xpdl.md](87-xpdl.md), with the same mapping as the
`.bpm` reader ([74](74-bizagi-bpm.md)). **No XPDL conformance claim:** the wording is "writes XPDL 2.2" / "XPDL 2.2 export".
No XPDL schema is shipped and no XSD validation was run.

## What it writes

`Engine::export_xpdl(page)` takes the same page model as `export_bpmn(page)` (the BPMN stencil shapes and glued connectors of the
shown page) and returns the XPDL 2.2 XML plus notes for what the XPDL mapping cannot carry; it changes nothing. The XML is one
`Package` in `http://www.wfmc.org/2009/XPDL2.2` with `PackageHeader` (`XPDLVersion` 2.2, `Vendor` LayoutCraft) and:

- `Pools/Pool` with `Id`, `Name`, `Process`, `BoundaryVisible`, `NodeGraphicsInfo`, `Lanes/Lane` (name, graphics, extended
  attributes) for collaboration participants; a process with lanes but no pool shape gets a pool around its lane shapes.
- `WorkflowProcesses/WorkflowProcess` with `ProcessHeader/Description`, `ActivitySets/ActivitySet` for embedded/ad-hoc/transaction/
  event sub-processes (`AdHoc`, `TriggeredByEvent`, `BlockActivity ActivitySetId`, `View` expanded/collapsed), `Activities`, `Transitions`,
  `DataObjects`, `DataStoreReferences` and inline `ExtendedAttributes`.
- Activities: tasks of every type (`Implementation/Task` and `TaskUser`/`TaskService`/`TaskSend`/`TaskReceive`/`TaskManual`/
  `TaskScript`/`TaskBusinessRule`), call activities (`Implementation/SubFlow Ref`), gateways (`Route GatewayType`, `ExclusiveType="Event"`
  for event-based), events (`Event/StartEvent`, `EndEvent`, `IntermediateEvent` with trigger/result, timer/conditional/link/compensation/
  error/terminate/cancel trigger children, boundary `IsAttached`/`Target`, throw `CatchThrow="THROW"`), loops (`Loop LoopType`),
  descriptions (BPMN documentation as XPDL `Description`), inline extended attributes (shape data rows that are not internal `BPMN_*` or
  `Description`), and `NodeGraphicsInfos` from the page diagram.
- Transitions (`Transition From/To`, `Condition` with `CONDITION` + `Expression` or `OTHERWISE` for default flows, `ConnectorGraphicsInfos`
  waypoints, name, extended attributes).
- `MessageFlows` (`MessageFlow Source/Target`, waypoints), package `Artifacts` (`Annotation` from a text annotation, `Group`), package
  `Associations` (with waypoints), package `DataStores` (from data store roots), and data objects/store references with graphics.
- Ids drop the reader's `Id_` prefix (the reader adds it back), so ids round-trip as `Id_<raw>` as Bizagi's XPDL does. Coordinates are
  BPMN diagram pixels (the same system as the read side).

## What the XPDL mapping cannot carry (returned in `notes`)

- Activity data inputs/outputs, input/output sets and data associations attached to activities (counted in `notes`).
- Data object references (`DataObjectReference`; counted in `notes`).
- Flow items outside the mapping and non-data-store root definitions (messages, signals, errors, escalations; event triggers are still
  written by kind).
- Loop conditions/counts (only the loop type is written), event `cancelActivity`/`isInterrupting` (the XPDL reader does not read them),
  extension elements and other BPMN content that is not part of the XPDL mapping.
- A source-only element without a diagram shape gets no position; a reader places it with its default box (reported as a repair).

## Hosts

- **App:** File > Export lists `XPDL 2.2 (the current page as an XPDL process file, from the shapes of the BPMN stencil)`; the status line
  reports the export and any notes.
- **MCP:** `export` format `xpdl` returns the XPDL text (or writes it below the root with `path`); the oracle tool list is updated; the tool
  count stays 135.
- **Engine:** `Engine::export_xpdl(page)` returns `BpmnExport` (text and notes), and `layoutcraft_bpmn::xpdl::write_xpdl(&Definitions)`
  returns `(text, notes)` or refuses a model without a process.

## Tests

- `cargo test -p layoutcraft-bpmn --offline --test xpdl`: the reader tests plus the writer round trip on the self-authored plain XPDL
  fixture (pools, lane, activities, condition, descriptions, inline `Owner` and attachment-name rows, graphics; notes empty; no dangling
  or repair findings; a model without a process refused).
- `cargo test -p layoutcraft-engine --offline --test xpdl_export`: an imported BPMN page with two pools, lanes, message flow, gateway
  with default and condition, boundary timer event, terminate end, data object and annotation exports as XPDL, imports back and compares
  element and flow totals, pools, message flows and key node kinds with the original; a blank page and a missing page are refused.
- App frame test `the_export_pane_offers_xpdl_2_2`; MCP test `a_plain_xpdl_file_is_imported_over_mcp_and_exported_as_bpmn` also checks
  `export` format `xpdl` to text and to a file below the root, and refusal outside the root.

## Limits

- No XSD validation and no claim that a third-party XPDL tool imports the output as written; only our own reader round trip and the
  mapping above were tested. Not opened in Bizagi Modeler, Cameo or another tool by hand.
- Extended attributes from page Shape Data are only those present on the BPMN model (`common.properties`); internal BPMN rows and
  documentation descriptions are not written as `ExtendedAttribute`.
- One page per file: XPDL `Pages` multiple diagrams are not generated; call `export_xpdl` for another page.
- The XPDL writer does not write BPMN extension elements, data I/O sets or activity data associations, loop conditions/counts, or
  boundary interrupting flags; see the notes above.
