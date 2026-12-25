# 87. Plain XPDL 2.2 import (read-only)

Status: read-only import of plain XPDL 2.2 files built 2026-12-25 in the BPMN implementation loop (BP-62 import slice):
`rust/layoutcraft-bpmn/src/xpdl.rs` (public reader) and the shared XPDL mapping in `rust/layoutcraft-bpmn/src/bizagi.rs`,
`Engine::import_xpdl` (and `import_bpmn` by content), the desktop app, MCP `import_bpmn` and the `--publish-doc` batch CLI.
The export writer is the next slice in [89-xpdl-export.md](89-xpdl-export.md). **No conformance claim:** the wording is "reads XPDL
2.2 files" / "writes XPDL 2.2"; never "XPDL compliant", "certified" or "conformant" (docs/72-bpmn.md, docs/74-bizagi-bpm.md and
section 4 of the private XPDL note).

## Scope and sources

- **Read-only XPDL 2.2 only.** The root must be `{http://www.wfmc.org/2009/XPDL2.2}Package`. XPDL 1.0/2.0/2.1 namespaces, BPMN 2.0 XML,
  Bizagi `.bpm` ZIP archives and unrelated XML are refused in words. A file with the 2.2 namespace but a different `XPDLVersion` in
  `PackageHeader` gets a note and is read as 2.2.
- **Sources and third-party files.** The reader was written from the public element and attribute names of XPDL 2.2 as recorded in the
  private standard note; no specification text, schema annotation, Bizagi template, example or third-party XPDL file was copied. No XPDL
  schema is shipped or used for XSD validation. `fixtures/public/xpdl/minimal.xpdl` is our own hand-written fixture (its README records
  provenance).
- **Content detection.** `layoutcraft_bpmn::xpdl::looks_like_xpdl` parses the XML root; `read_xpdl` refuses anything whose root is not
  `Package` in the 2.2 namespace. `Engine::import_bpmn` routes a plain XPDL file to this reader by content even through the BPMN call;
  `Engine::import_xpdl` does the same explicitly. File extension checks in the hosts are only a convenience.

## Mapping

The model and diagram mapping is the shared XPDL builder documented in [74-bizagi-bpm.md](74-bizagi-bpm.md): pools and lanes, tasks and
task types, events and trigger/result kinds, gateways (`Route`), embedded sub-processes (`BlockActivity`/`ActivitySet`), call activities,
loops, transitions with condition expressions and `OTHERWISE` defaults, message flows, data objects/stores/references, data
inputs/outputs and associations, artifacts, associations, `NodeGraphicsInfos`/`ConnectorGraphicsInfos`, descriptions and rich-text
decoding. Plain-file specifics:

| Plain XPDL part | What the reader does |
|---|---|
| `Package` with `WorkflowProcesses`, `Pools`, `Lanes` | One `Diagram` per file combining the processes (a hidden default pool is kept in the model and skipped when drawing, with a note); each visible pool becomes a participant/pool shape and its lanes a `laneSet` |
| `Activity/ExtendedAttributes/ExtendedAttribute` (and on pools, lanes, processes, transitions, data, artifacts) | Inline values become Shape Data rows named after the attribute (HTML decoded to plain text, entities decoded); keyed by the native element id |
| Attachment path value (an absolute drive path or a path with a `Files` folder) | Only the file name is stored as the Shape Data value and reported; the source path is never stored or shown |
| `RuntimeProperties` extended attribute | Skipped and counted in the report; it is a workflow-engine setting |
| `Performers`, `Deadline`, `SimulationInformation` | Not imported; each non-empty occurrence is counted and reported |
| `Applications`, `TypeDeclarations`, `ExternalPackages`, `Participants` | Not imported; counted and reported when present |
| `PackageHeader` | `XPDLVersion` disagreement with 2.2 is a note; a vendor name is kept only as a note; description becomes package documentation as `.bpm` does |
| Diagram page list (`Pages`) | Not used: one diagram is made from the package's pools, processes and activities |

Every repair, skipped part and unresolved reference is in the returned `Report` (shown in the app status line, MCP JSON `losses` and CLI
`publish.log`). Nothing is silently dropped.

## Hosts

- **App:** `.xpdl` is in the open and drag-and-drop drawing filters; loading it calls `Engine::import_xpdl`, draws the page with our BPMN
  stencil, shows the import notice and leaves `loaded_path` unset so Ctrl+S cannot write over the `.xpdl` file (Save asks for a `.vsdx`
  name as for `.bpmn`/`.bpm`). The browser picker lists `.xpdl` too.
- **MCP:** `import_bpmn` accepts `.xpdl` (read-only) beside `.bpmn` and `.bpm`; the tool count stays 134 and the oracle tool list is
  updated.
- **Batch CLI:** `layoutcraft-app --publish-doc` accepts `.xpdl` inputs beside `.bpmn`, `.bpm`, `.vsdx` and `.layoutcraft.json`.
- **After import:** `export_bpmn` writes the model as BPMN 2.0 XML, and the model-wide documentation exports work on the imported page.

## Tests

- `cargo test -p layoutcraft-bpmn --offline --test xpdl`: the public fixture (processes, lane, task/event kinds, flow condition,
  inline `Owner` row, attachment kept by file name only with no source path, all reported unsupported parts, no dangling/repair
  findings); refusals of BPMN 2.0 XML, older XPDL namespace, wrong root, a `.bpm` ZIP, DTD, non-XML and truncated XML; the
  `XPDLVersion` note.
- `cargo test -p layoutcraft-engine --offline --test xpdl_import`: `import_xpdl` draws the fixture, keeps `Owner` and `Anhang` Shape Data
  (no path), exports as `.bpmn`; `import_bpmn` detects plain XPDL by content; `import_xpdl` refuses BPMN 2.0 XML, XPDL 1.0 and junk.
- App frame test `opening_a_plain_xpdl_file_draws_it_and_does_not_make_it_the_save_target`; MCP test
  `a_plain_xpdl_file_is_imported_over_mcp_and_exported_as_bpmn`; CLI test `publish_doc_publishes_a_plain_xpdl_input`.
- Existing `.bpm` reader tests still run unchanged: the shared builder and the `.bpm` entry point were not given new behaviour.
- The new reader messages and notes are in the German and Spanish engine tables (`locales/engine.de.json`, `engine.es.json`), and
  `enginetext` checks their marks against the source.

## Limits

- **Import slice:** this note describes the read side; the export writer is [89-xpdl-export.md](89-xpdl-export.md), so a round trip
  is now possible through our own writer and reader.
- Only XPDL 2.2 (the namespace Bizagi's export and the public spec use); XPDL 1.0/2.0/2.1 are refused, not converted.
- Workflow runtime detail (performers, deadlines, simulation information, applications, type declarations, external packages,
  participants) is reported as not imported; it is not turned into Shape Data.
- XPDL `Pages` are not mapped to multiple diagrams; one diagram is made per file.
- No XSD validation was run (no schema is shipped); the reader is lenient and reports what it could not map.
- Tested against our own hand-written fixture only; no third-party `.xpdl` file is in the repository, and no file was opened in Bizagi
  Modeler, Cameo or another tool by hand.
