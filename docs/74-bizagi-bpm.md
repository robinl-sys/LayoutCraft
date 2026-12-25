# 74. Bizagi Process Modeler `.bpm` import (read-only)

Status: read-only import in `rust/layoutcraft-bpmn/src/bizagi.rs`, wired through the engine, the desktop/app host and MCP
`import_bpmn`. **No writer:** LayoutCraft never writes a `.bpm` file. After import the drawing is an ordinary LayoutCraft drawing and
can be saved as `.vsdx`, `.layoutcraft.json`, or exported as `.bpmn`.

## Scope and wording

- The container and model are read as described below, from files the project owns (private corpus, Modeler 4.3.0.008) and one older
  third-party example (Modeler 3.2.6.094) kept only in the private validation tree. The format is not published by its vendor; support is
  stated only for what was observed in those files. No claim of "Bizagi compatible" is made for editing or saving, because saving is
  not implemented.
- The output is a BPMN model drawn with our own BPMN stencil (`docs/72-bpmn.md`). Wording remains "based on BPMN 2.0".
- No vendor binary, installer, icon, resource or schema was opened; only the container and XML parts were read.

## Detection (content, not extension)

A file is read as `.bpm` when it starts with a ZIP local header and opens as a ZIP, contains `ModelInfo.xml` whose root is
`BizAgiModelInfo`, and contains at least one `*.diag` entry that is itself a ZIP with `Diagram.xml` whose root is
`{http://www.wfmc.org/2009/XPDL2.2}Package`. Anything else (including unrelated formats that use the `.bpm` extension) is refused with
"not a Bizagi Process Modeler .bpm file". The engine checks the bytes, so MCP/app extension checks are only a convenience.

## Container and model

- Outer ZIP: `ModelInfo.xml` (version fields), `Documentation/<id>.xml` (custom attribute definitions), and one or more `*.diag` entries.
  `Users/`, `Preferences.bpp`, `Participants.xml`, `Actions.xml` are ignored and reported once. Empty `BPSim*.xml` simulation scaffold parts are ignored and reported; non-empty BPSim parts are read as BPSim 1.0/2.0 and mapped to `SIM_*` Shape Data rows on the drawn elements and named scenarios, with unmapped items reported ([108](108-simulation-bpsim.md), [109](109-simulation-bpsim-scenarios.md)).
- Each `.diag` is a nested ZIP: `Diagram.xml` is XPDL 2.2 (`http://www.wfmc.org/2009/XPDL2.2`) with a small Bizagi dialect; optional
  `ExtendedAttributeValues.xml` and `Files/…` attachment entries are read for names/values only.
- ZIP entries are read in memory with size/entry limits; archive names are never extracted to disk. XML parsing uses the same bounded,
  DTD-refusing parser as `.bpmn` (`crate::xml`).
- Every native object gets the `Id_<same GUID>` BPMN id that Bizagi's own `.bpmn` export uses, so ids line up with paired exports.

## Mapping

| Native | BPMN model/diagram |
|---|---|
| `Pool` (hidden/zero-size default) | participant + process kept in the model; not drawn as a pool; reported |
| `Pool` visible, `Lane` | participant/process, `laneSet`/`lane` (members from geometry), pool/lane shapes |
| `Activity/Event` start/end/intermediate | `startEvent`/`endEvent`/`intermediateCatchEvent`/`intermediateThrowEvent`; catch/throw from `CatchThrow`/`IsThrow` and trigger kind (plain intermediate = throw, as in the vendor export) |
| boundary `IntermediateEvent` | `boundaryEvent` with `attachedToRef` when `Target` is present; no host is guessed when missing |
| `Trigger*`/`Result*` children | event definitions (message/timer/error/escalation/signal/conditional/link/terminate/cancel/compensate); multiple/parallel-multiple from nested triggers |
| `Implementation/Task` children | generic/user/service/send/receive/manual/script/business-rule tasks |
| `Route` | exclusive (default), parallel, inclusive, complex, event-based; `OTHERWISE` becomes the source's default flow |
| `BlockActivity` + `ActivitySet` | sub-process/transaction/ad-hoc/event sub-process with nested content; `View=EXPANDED`/`Expanded=true` draws it open with bounds grown to hold its content |
| `Implementation/SubFlow` | call activity; missing reference reported |
| `Loop` | standard or parallel multi-instance loop marker |
| `Transition` + `Condition` | sequence flow, condition expression; empty `CONDITION` becomes unconditional and is reported; missing `From`/`Target` kept empty and reported |
| `MessageFlow` | message flow between pools, with waypoints |
| `DataObject`, `DataStore`, `DataStoreReference` | data object (collection flag), data store root, data store reference |
| `DataInput`/`DataOutput` + `InputSets`/`OutputSets` | activity `ioSpecification` (inputs, outputs, sets) and `dataInputAssociation`/`dataOutputAssociation` on the owning activity; inputs/outputs without a diagram shape are not drawn |
| `Artifact` annotation/group, `Association`, `DataAssociation` | text annotation, group, associations; data associations become activity input/output associations (no separate connector drawn) |
| `NodeGraphicsInfos`, `ConnectorGraphicsInfos` | `BPMNShape` bounds/labels, `BPMNEdge` waypoints (coordinates used as BPMN pixels) |
| `ExtendedAttributeValues` LongText | Shape Data row named after the attribute, value as plain text (HTML stripped/entities decoded); since 2026-12-24 the `Documentation/*.xml` definitions also become typed extended attribute definitions in the document metadata part and the values are shown there ([80](80-bpmn-documentation.md)) |
| `Description` / `Documentation` | plain-text `Description` Shape Data row (and model documentation); HTML tags/entities decoded |
| FileEmbedded attachment value | Shape Data row with its display name only; bytes and source path are not imported or shown; reported by name and size |

## Multiple diagram pages

A `.bpm` can hold several `*.diag` entries (the private 3.2.6 example has two). The reader keeps each as a `Diagram` with its own
collaboration/processes; `Engine::import_bpmn` draws each on its own LayoutCraft page, named from the diagram and sized to its
content, and reports `pages` in `BpmnImport`. Per-page `.bpmn` export merges against the collaboration holding that page's
participants, so exporting one page does not import the other page's processes into it.

## What is reported, not silently dropped

`Report` findings are returned in `losses` (app status line, MCP JSON):

- version written (`CreationVersion`/`FilePersistenceVersion`) and a note when it is outside the versions seen;
- ignored user profiles/preferences and empty simulation scaffold parts; BPSim parts mapped/unmapped and their notes (see [108](108-simulation-bpsim.md));
- hidden default pool skipped;
- unknown activity kinds or event trigger children, repairs;
- malformed references (missing boundary host, missing flow source/target, call activity without target, data association
  without endpoint) and data associations that cannot attach to an input/output;
- empty `CONDITION` transitions treated as unconditional;
- attachments (display name and bytes, never the stored absolute path);
- elements/data inputs/outputs not drawn, collapsed sub-process content not shown, routes re-routed;
- legacy custom/description Shape Data rows stay on the imported page; since 2026-12-24 the mapped extended attribute definitions and values are written into our own `lcd` extension in `.bpmn` ([80](80-bpmn-documentation.md)), while the old raw rows are not.

## Evidence and tests

- The private format note and private corpus are described in `docs/38-private-fixtures.md`; the nine own models (4.3.0.008) and the
  older example stay private and are not published.
- `rust/layoutcraft-bpmn/tests/bizagi.rs`: reads the private corpus when present and compares nodes/flows with the paired `.bpmn`
  exports (all nine match); checks events, gateways, pools/lanes/multiplicity, sub-processes, data, custom attributes, descriptions,
  attachment notes without paths, multi-page example, and content-based refusal.
- `rust/layoutcraft-engine/tests/bizagi_import.rs`: draws every corpus `.bpm`, exports each page, and checks that all elements, data
  associations and their types survive; checks the external example's two pages and the public fixture.
- Plain `.xpdl` files use the same XPDL mapping through a new front end: [docs/87-xpdl.md](87-xpdl.md) (`layoutcraft-bpmn/src/xpdl.rs`,
  `layoutcraft-engine/tests/xpdl_import.rs`). The `.bpm` container reader here is unchanged.
- `fixtures/public/bpm/minimal.bpm` is our own hand-written fixture (`README.md` there records provenance), used by public tests of the
  reader, engine, MCP and app.
