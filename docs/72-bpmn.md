# 72. BPMN 2.0: scope, decisions and evidence

Status: phase 0 (the file layer). Branch `bpmn/phase-0`. Nothing here is drawn yet; this note says what is built, what it rests on and how
the standard is named.

## What this adds

LayoutCraft reads and writes **BPMN 2.0 XML** (`.bpmn`) next to `.vsdx`. A BPMN file has two parts that the code keeps apart:

- the **semantic model** (what the process is: processes, collaborations, flow nodes, flows, data, events and their definitions), and
- the **diagram interchange** (where and how it is drawn: a flat, ordered list of shapes and edges with bounds, waypoints and labels).

The crate is `rust/layoutcraft-bpmn`. It has no I/O, no drawing and no execution engine. It turns bytes into a model and a report, and a model
into text. Per rule 8 of `AGENTS.md` it is engine-level code, so the desktop app, the browser host and the MCP server get the same result; it
uses no clock and no `Instant`, so it also builds for WebAssembly.

## How the standard is named

- Until a conformance class of the specification is met in full, the product says **"based on BPMN 2.0"**. It never says "BPMN 2.0
  compliant" or "certified" for a partial match.
- The first target is the *process modeling conformance* sub-classes in the order **descriptive, then analytic**, then the full class.
  `docs/73-bpmn-coverage.md` is the element-by-element table that decides when a sub-class can be claimed.
- Execution semantics, BPEL export and choreography animation are out of scope.
- The specification text is not copied here or anywhere in the repository. Documents cite it by element name and section only.

## Decisions

1. **Separate crate for the semantics.** `layoutcraft-bpmn` owns the BPMN model. The drawing side (masters, Shape Data, the mapping between a
   drawn page and the model) is a later phase and lives in the engine, so `.vsdx` stays the primary format and `.bpmn` is an equal open and
   save format.
2. **Lenient reader, loud report.** The standard asks importers to cope with incomplete models, and files written by other tools often are.
   A missing id is made up, a missing target namespace is written empty, a number that is not a number is read as 0, a reference to nothing
   is kept. Each of these is a finding in the `Report` (`Repaired`, `Dangling`), so the person is told. Elements and attributes the model
   does not read are kept as written (`NotUnderstood`), and so is content of other vocabularies (`Extension`).
3. **Nothing is lost silently.** Extension elements, foreign attributes and unknown children travel with the element they were on and are
   written back. This is a stronger promise than the schema asks for, and the main reason a file can go through LayoutCraft and back to a
   tool that needs its own extensions.
4. **Deterministic writer.** The same model gives the same bytes: UTF-8, two-space indentation, the namespace prefixes of the source file
   (so prefixed names inside text, such as the value of `xsi:type`, keep their meaning), and the children of each element in the order the
   schema lists them (documentation, extension elements, incoming and outgoing, input and output, resources, loop characteristics).
5. **Hostile input.** Size (64 MB), nesting depth (256) and node count (4 million) are limited, and a
   diagram position or size beyond 1,000,000 units is replaced by 0 and reported; a DOCTYPE is refused so no entity can expand;
   the encodings read are UTF-8, UTF-16 with a byte order mark, ISO-8859-1 and Windows-1252, and any other declared encoding is refused with a
   plain message. `tests/hostile.rs` holds the tests.
6. **Diagram interchange is read as written.** Shapes and edges are one ordered list (the order is the drawing order), coordinates are kept as
   numbers, and a missing bounds is repaired and reported. The diagram carries no colour, as the standard says; colour belongs to a
   vendor extension and travels as one.

## Evidence

- The **specification and the XML schemas** of the Object Management Group are the normative reference. The specification is BPMN 2.0.2
  (the PDF produced in December 2013, SHA-256 `d3d9258a...22f2`); a maintainer fetched it by hand (the site refuses scripted downloads) and it
  is kept outside both repositories, in the git-ignored `examples/standards/bpmn/`. It is read by element name and section number only; no text,
  table or figure is copied. The five schema files are kept beside it. `tools/bpmn-schema-check.sh` writes every public fixture and every reference file back out and validates the result against them (JDK validator, no third-party code); all 24 files are valid. Running it found four child-order mistakes in the first writer (process-level io specification, auditing and monitoring, event properties, lane partition elements); they are fixed and `the_order_of_children_follows_the_schema_even_when_the_file_has_another` guards them.
- **Weekly check (2026-12-23):** `.github/workflows/bpmn-schema.yml` runs the same script on the public fixtures. It downloads the five schema
  files from omg.org (`/spec/BPMN/20100501/`), which on that date were byte-identical to the local copies, and compares them with
  `tools/bpmn-schema-check/schema.sha256`. The schemas are not committed. A checksum failure means OMG serves different files: read the change
  before recording new checksums. The reference files are not in CI.
- The **BPMN Model Interchange Working Group** publishes a public set of reference files (tests A.1.0 to A.4.1, B.1.0, B.2.0 and C.1.0 to
  C.10.0) under CC BY 3.0. They are third-party data, so by rule 17 they are **not committed**. The test
  `the_reference_files_of_the_interchange_working_group_read_and_write_stably` reads `.cache/miwg-bpmn/*.bpmn` when the folder exists (it is
  git-ignored) and passes silently when it does not. To use it, put the reference files in that folder; the attribution is: BPMN MIWG test
  suite, CC BY 3.0, https://github.com/bpmn-miwg/bpmn-miwg-test-suite. On the 22 reference files so far, each one reads, writes, reads again
  to an equal model, and writes the same bytes a second time. `cargo xtask bpmn-miwg` draws, renders, checks and writes each file back and
  prints the pass, partial and fail table in [77-bpmn-miwg.md](77-bpmn-miwg.md) (the stricter `bpmn_miwg.rs` test still fails on the cases
  that lose a node, until they are fixed).
- Our own fixtures are in `fixtures/public/bpmn/` (README there records the provenance: hand-written from the element names of the
  vocabulary, an invented extension namespace, no file or sample of any other project).

## What is not done yet

The file layer and Phase 1 are built (below). Documentation authoring and typed extended attributes are built since 2026-12-24 ([80](80-bpmn-documentation.md)): the `BPMN_Documentation` row, process documentation and attribute definitions in the document metadata part, typed values in Shape Data rows, the Process > Documentation window, eight MCP tools and attribute columns in the documentation exports. Dedicated element properties, transform commands and flow markers are built since 2026-12-24 ([82](82-bpmn-properties.md)): the Process > BPMN Properties window and context menu entry, reference and reusable-target pickers, task/event/sub-process/loop/gateway transforms and the default/conditional line ends. Performers and resources are built since 2026-12-24 ([84](84-bpmn-performers.md)): model-wide Role/Entity definitions in the metadata part, process and activity assignments (the `BPMN_Performers` Shape Data row on activities), `.bpmn` `<resource>` roots and `<performer><resourceRef>` elements, the Process > Performers window, six MCP tools and a Performers column in the documentation exports; the definitions are also the `defaultResources` for a later simulation Level 3. Multi-page export, data input/output drawing and event data associations are built since 2026-12-24 ([85](85-bpmn-multipage.md)): exporting one page of a multi-page file keeps the other pages' elements in the written model, process and activity data inputs/outputs are drawn from their ioSpecification, event data associations are drawn and kept, and the reader's dangling check knows raw kept element ids; per-page behaviour is documented (a model-wide multi-diagram export command is not built). Model-wide BPMN documentation is built as a first slice since 2026-12-24 ([86](86-bpmn-model-docs.md)): `Engine::bpmn_model_documentation` and `bpmn_model_documentation_docx` publish selected pages in order as one interactive HTML document (process list, search, element anchors and deep links), one Word document (a section and diagram per page) and one CSV/Excel elements table with a Page column; app File > Export and MCP `export` formats expose them. Not built yet: Save as `.bpmn` as the normal save, editing root definitions (messages, signals, errors, escalations, processes, global tasks), the compensation
sign together with a repetition sign or on an open sub-process (activities without either have it since 2026-12-23; the ad-hoc
marker belongs to ad-hoc sub-processes only, which have it) (shape names are German and Spanish since 2026-12-23,
not reviewed by a native speaker; XSD validation runs weekly in CI since 2026-12-23). A message, signal, error or escalation
name typed in the `BPMN_Ref` row is written as a reference to the root element of that name, added if there is none. The coverage table
lists, per element of the vocabulary, whether it is read, written, kept as written, drawn, validated and tested.

## Phase 1: pages (2026-12-17)

- **Stencil.** `stencils/src/bpmn` (153 masters, `BPMN` in the Shapes panel) is our own notation art, generated by `tools/make-bpmn-stencil-sources.py`.
  `layoutcraft-bpmn/src/notation.rs` maps a model element to a master name and back; a test compares it with the stencil sources.
- **Import.** `Engine::import_bpmn` draws a `.bpmn` file as a new drawing: the bounds of the diagram when the file has one, a layered layout when it has
  none. Every drawn element carries the Shape Data rows `BPMN_Id` and `BPMN_Type`; the names of events, gateways and data are separate text shapes
  (`BPMN_LabelOf`), pool and lane titles sit in their band. What was repaired, not understood or not drawn is returned as `losses` (elements the
  diagram does not show, sub-process content without a diagram, the routes of connections, which are routed again).
- **Export.** `Engine::export_bpmn` writes a page back: the master of each shape gives its element, pools become participants with a process, lanes
  take the nodes whose centre they hold, an expanded sub-process holds what lies inside it, a boundary event is attached to the activity whose border
  it sits on, glued connectors become sequence flows, message flows (between pools), associations. What a drawing cannot say (the message a flow carries,
  a condition, a timer value, extension content) is not invented by the page itself.
- **Imported files (2026-12-23).** A `definitions` `import` of another BPMN file is followed by the desktop app and MCP `import_bpmn`
  (`Engine::import_bpmn_linked`; `layoutcraft-bpmn/src/imports.rs`): only locations beside or below the opened file, at most 32 files. Their
  root elements and diagram pages are added, prefixed references into them (`processRef`, `calledElement`, the diagram's elements) are
  resolved, and the export writes one file without those imports. A part whose ids the drawing already has is left out, and every file
  read, refused or missing is named in the losses. The browser build does not read imported files and says so.
- **Drill-down (2026-12-23).** A drawn sub-process or call activity whose content has a diagram page of its own (in this file or an
  imported one) gets a page link to that page: Ctrl+click follows it and Back returns. No page is made for content without a diagram.
- **Diagram-interchange limits.** A black-box pool (no process) is drawn as an empty pool, also when the file has no diagram, and message
  flows may end on it. Participant bands belong to choreography diagrams, which are kept as written and not drawn.
- **Documentation as PDF.** There is no separate PDF writer for the documentation: the HTML page has print styles (the diagram scales to
  the paper, table headers repeat), so "print to PDF" in a browser gives it. The printed result has not been checked by hand.
- **Kept from the file.** A drawing made by `import_bpmn` remembers the model of its file (`BpmnSource`, dropped when another document is opened). An
  export merges back, by element id, what the page cannot say: conditions, default flows, timer values and message references of event definitions,
  call targets, loop details, documentation and extension content, the ids of processes and the collaboration, and the root elements the page has
  no notation for (messages, errors, item definitions, ...). Elements the diagram never showed are carried along; an element that was drawn and
  deleted by hand stays deleted. A drawing that did not come from a file is written with ids made from its shapes.
- **Template (2026-12-21).** File > New from template (and MCP `new_from_template`) has a **BPMN diagram** built-in starter of our own: one pool
  with two lanes (Sales and Warehouse), an order received, checked and approved at an exclusive gateway (conditional yes to packing, default no
  to rejected), packed, shipped and ended, with six sequence flows. Its hand-written BPMN string (in `builtin_templates.rs`, written for this
  template) goes through the same reader and BPMN stencil masters on the page the template made, so US Letter, A4 and metric units are kept and
  the drawing carries Shape Data and exports as `.bpmn`. Test `the_bpmn_template_is_a_pool_with_two_lanes_that_exports_as_bpmn`.
- **Process documentation, HTML (2026-12-21).** `Engine::bpmn_documentation(page)` returns a `BpmnDocumentation` (standalone HTML and the export's
  notes) built from `export_bpmn`: the processes, pools and collaboration, the diagram as inline SVG, a table of flow nodes and sequence
  flows (name, type in words, pool/lane, documentation), the export's notes about what the page cannot say as BPMN, and a small glossary;
  all text from the model is HTML-escaped. Test `process_documentation_lists_processes_elements_lanes_and_the_diagram`. MCP `export`
  takes `format: "bpmn-doc"` (returns the HTML or writes a `.html` file below the root), and the desktop app's File > Export has
  **Process documentation (HTML)** for the current page as `.html` (app test `the_export_pane_offers_bpmn_process_documentation`). Not built
  yet: nothing more for Word; a Word document with the sections of the HTML page (the diagram as a picture) is
  made since 2026-12-22 (`bpmn-docx`; not opened in Word). The elements table is also saved as an Excel workbook since 2026-12-22 (`bpmn-xlsx`, **Process elements
  (Excel workbook .xlsx)**; text cells only; not opened in Excel); since 2026-12-22 the elements table can also be saved as CSV (`bpmn-csv` in MCP,
  **Process elements (CSV)** in File > Export), which a spreadsheet opens. A cell that would read as a formula gets a leading `'`.
- **MCP.** `import_bpmn` (a `.bpmn` file below the root, drawn on a new page, returns the losses) and `export_bpmn` (writes a `.bpmn` file below the
  root, returns the notes); both refuse paths outside the roots the server started with (107 tools).
- **Desktop app.** File > Open takes `.bpmn` (the drawing is not tied to the file, so Ctrl+S never writes a drawing over it; the status line says what
  was not drawn), and File > Export has "BPMN 2.0" for the current page. The browser build is the same app and its file chooser accepts `.bpmn` (not tried by hand in a browser). Not built: Save as
  `.bpmn` as the normal save.
  The BPMN diagram starter is described under Template below.
- **Checks.** `layoutcraft-bpmn/src/check.rs` states the rules by element name, in our own words: start and end events present and used as such,
  nothing leading to or from a flow node without reason, boundary events with a host and a trigger (same scope; error, cancel and compensation always
  interrupting; cancel only on a transaction sub-process), gateway ways out with a condition or a default, event-based gateway targets and
  process-starting event-based gateways without incoming flows, sequence flows that stay inside their process, message flows between pools with
  valid endpoint types (pools, activities, events) and a pool at each end, default flows, unique ids. `Engine::check_bpmn`
  checks what a page shows and names the shape of each finding; MCP `check_bpmn` returns them (135 tools), and the desktop app's Process > Check Process
  window shows them for the shown page (each with its severity and rule in words, a link that selects the shape, and a CSV list to save). While a
  connector is pulled from a BPMN shape, the drawing advice from the same rules outlines legal targets in green and refuses an illegal one with the
  reason in words ([83](83-bpmn-connections.md)). Passing the checks does not make a model complete or executable, and the checks are not a conformance claim.
- **Details as Shape Data.** A drawn element carries rows a person can read and edit: `BPMN_Condition` (a sequence flow, or a conditional event),
  `BPMN_Default` ("true" on the flow that is the default of its source), `BPMN_Timer` and `BPMN_TimerKind` (timeDate, timeCycle, timeDuration),
  `BPMN_Ref` (the message, error, escalation or signal an event refers to, by id) and `BPMN_Calls` (the element a call activity calls). An export
  writes what the rows say, over what the opened file said; a page drawn by hand gets its conditions and default flows this way. Process >
  BPMN Properties ([82](82-bpmn-properties.md)) shows these rows with dedicated fields and pickers for references and reusable targets, transforms
  an element to another BPMN master, and draws the slash on the default flow and the hollow diamond on a conditional flow as line ends. Not built:
  editing the root definitions themselves (a reference can name an existing root or type a new name).
- **Sub-processes without a diagram.** The automatic layout draws a sub-process that holds elements open, as big as what it holds (the columns of
  its content inside it, nested sub-processes the same way), and the export writes the content back inside it. Not done yet: compensation and
  ad-hoc markers on every activity, data associations as such (a data association is drawn as a dotted link; since 2026-12-23 one between data and a task, sub-process or call activity is
  written as that activity's `dataInputAssociation` or `dataOutputAssociation` by the connector's direction, and is drawn on import
  also when the diagram edge does not name its ends; test `tests/bpmn_data.rs`).

## Bizagi `.bpm` import (2026-12-18)

`layoutcraft-bpmn/src/bizagi.rs` reads Bizagi Process Modeler `.bpm` files (nested ZIPs around XPDL 2.2 with a small dialect) into the same
BPMN model and diagram interchange, read-only: no `.bpm` is ever written. Detection is by content; pools/lanes, tasks, events, gateways,
sub-processes, data, conditions, custom extended attributes, plain descriptions and attachments (name only, reported) are mapped, each diagram
page becomes its own LayoutCraft page, and every skipped part or malformed reference is reported. The desktop app and MCP `import_bpmn` accept
`.bpm`, and the resulting drawing exports as `.bpmn`. Details, mapping table and limits: [docs/74-bizagi-bpm.md](74-bizagi-bpm.md).

## Plain XPDL 2.2 import, read-only (2026-12-25)

`layoutcraft-bpmn/src/xpdl.rs` reads a plain `.xpdl` file (one XML `Package` in `http://www.wfmc.org/2009/XPDL2.2`) into the same BPMN
model and diagram interchange, read-only: no `.xpdl` is ever written and no XPDL conformance is claimed. Detection is by the XML root and
namespace; `Engine::import_xpdl` is the explicit call and `Engine::import_bpmn` routes XPDL content to it as well. It uses the same XPDL
mapping as the `.bpm` reader (pools, lanes, tasks, events, gateways, sub-processes, data, conditions, graphics); inline
`ExtendedAttributes` become Shape Data, attachment paths are reduced to their file name (the source path is never stored or shown), and
XPDL-only workflow parts (performers, deadlines, simulation information, applications, type declarations, external packages,
participants, `RuntimeProperties`) are reported as not imported. The app open filters, MCP `import_bpmn` and `--publish-doc` accept
`.xpdl`. Details and limits: [docs/87-xpdl.md](87-xpdl.md). Exporting a page as XPDL 2.2 is the writer slice:
[docs/89-xpdl-export.md](89-xpdl-export.md).

## Visio BPMN-stencil mapping (2026-12-25)

Opening a `.vsdx` made with the Visio BPMN stencil maps its shapes to LayoutCraft BPMN stencil masters and `BPMN_*` Shape Data rows:
`Engine::map_visio_bpmn(page)` and `Engine::map_visio_bpmn_all()` read the measured `BpmnElementType`, activity/task/loop/sub-process,
event type/trigger, artifact/collection and connector/condition rows, replace each page root shape with the matching BPMN master
(keeping text, geometry and glued connectors) in one undo step, and list unmeasured or invalid combinations in `unmapped` without
touching them. Expanded sub-process group roots map once; their decorative children are dropped. The desktop app maps a `.vsdx`
automatically when it opens and shows the counts in the status line; MCP `open` does the same. The BPMN export also writes
`isCollection="true"` on a data object collection. Details, mapping table and limits: [docs/91-visio-bpmn-mapping.md](91-visio-bpmn-mapping.md).

