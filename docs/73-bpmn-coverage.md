# 73. BPMN 2.0 coverage

Element names only; no specification text. "Typed" means the element has its own place in the model (`rust/layoutcraft-bpmn/src/model.rs`)
and the reader and writer handle its attributes. "Kept" means it is read and written back as written but not interpreted. This table is the
file layer (phase 0); the notation, page mapping, import/export and the check rules are described in `docs/72-bpmn.md` and
`layoutcraft-bpmn/src/notation.rs` / `check.rs`. Tested is by `tests/roundtrip.rs` unless noted.

| Area | Elements | Read and written | Notes |
|---|---|---|---|
| Root | `definitions`, `import`, `extension`, `relationship` | typed (`relationship`, `extension` kept) | Namespace prefixes of the source are kept. |
| Collaboration | `collaboration`, `participant`, `messageFlow` | typed | Conversations, choreography and correlation are kept as written (`rest`). |
| Process | `process`, `laneSet`, `lane`, `childLaneSet`, `flowNodeRef` | typed | `isExecutable` kept as a flag only. |
| Activities | `task` and the user, service, send, receive, manual, script, business-rule tasks; `subProcess`, `adHocSubProcess`, `transaction`, `callActivity` | typed | Script text, implementation attributes and `ioSpecification` kept as written. |
| Loops | `standardLoopCharacteristics`, `multiInstanceLoopCharacteristics` | kind typed, body kept | The marker (loop, parallel, sequential) is known; the expressions are not interpreted. |
| Events | `startEvent`, `intermediateCatchEvent`, `intermediateThrowEvent`, `endEvent`, `boundaryEvent` | typed | `cancelActivity`, `isInterrupting`, `parallelMultiple`, `attachedToRef` typed. |
| Event definitions | message, timer, error, escalation, signal, conditional, link, terminate, cancel, compensate | typed | Any other `…EventDefinition` is kept whole and reported as not understood. |
| Gateways | exclusive, inclusive, parallel, event-based, complex | typed | `default`, `instantiate`, `eventGatewayType` typed. |
| Flows | `sequenceFlow`, `conditionExpression` | typed | `xsi:type` of the expression is kept as a namespace-qualified name and written with the file's own prefix. |
| Data | `dataObject`, `dataObjectReference`, `dataStoreReference`, `dataStore`, `dataInputAssociation`, `dataOutputAssociation` | typed | `dataInput`, `dataOutput`, `inputSet`, `outputSet` on events and activities are kept as written. |
| Artifacts | `textAnnotation`, `association`, `group` | typed | `category` and `categoryValue` are kept as root elements as written. |
| Root definitions | `message`, `signal`, `error`, `escalation` | typed (id and name) | Items, structures, interfaces and resources are kept as written. |
| Documentation and extensions | `documentation`, `extensionElements`, foreign attributes | kept | Round trip is exact in content; whitespace between elements is not kept. |
| Diagram interchange | `BPMNDiagram`, `BPMNPlane`, `BPMNShape`, `BPMNEdge`, `BPMNLabel`, `BPMNLabelStyle`, `Bounds`, `waypoint`, `Font` | typed | Order of shapes and edges is kept. |

## Findings the reader reports

| Kind | When |
|---|---|
| Repaired | an id is missing or used twice, `targetNamespace` is missing, a flow has no source or target, a number or a flag is malformed, a shape has no bounds, a diagram has no plane |
| Dangling | a reference (flow end, default flow, attached activity, lane member, process of a participant, diagram element) points at no id in the file; references with a prefix are not checked |
| NotUnderstood | a BPMN element the reader has no place for, or an unknown event definition; kept as written |
| Extension | content of a vocabulary other than the BPMN model, the diagram interchange and the shared types |
| Note | information for the person: the other tool's version, a skipped hidden pool, empty conditions, kept data associations or attachments (`.bpm` reader) |

## Conformance claim

None yet. The wording stays "based on BPMN 2.0" (`docs/72-bpmn.md`). A sub-class is claimed only when every element it requires is drawn,
read and written, and the check of the diagram exists for the analytic class.

## Reference files drawn and written back (2026-12-18)

`rust/layoutcraft-engine/tests/bpmn_miwg.rs` draws each of the 22 interchange reference files (kept locally, never committed) as a page, writes the page back
and compares. Result of the run: every file is drawn; the written file reads without repairs or dangling references; no element of any file is missing
from the written file (what the diagram does not show, or the page has no notation for, is carried from the file, not drawn). The import says what it
did not draw in `losses` (between 1 and 31 notes per file). Weakest drawings: C.10.0 (6 shapes of 20 elements are drawn), C.4.0 and C.5.0 (a quarter to
a fifth of the elements are not drawn). The test takes about two and a half minutes (each drawn shape is one edit of the package).
The 22 written files validate against the schemas of the standard (`tools/bpmn-schema-check.sh` writes them too and checks them, with the fixtures).
