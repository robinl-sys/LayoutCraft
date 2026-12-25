# 91. Visio BPMN-stencil mapping

Status: Visio BPMN-stencil mapping built 2026-12-25 in the BPMN implementation loop (BP-61 slice):
`layoutcraft-engine/src/bpmn_visio_engine.rs` (`Engine::map_visio_bpmn`, `Engine::map_visio_bpmn_all`), automatic mapping of a
`.vsdx` opening in the desktop app and through MCP `open`. A drawing made with the Visio BPMN stencil carries its BPMN meaning in
Shape Data rows inherited from the stencil master; the engine recognises those shapes, replaces them with the matching LayoutCraft
BPMN stencil masters, writes our `BPMN_*` rows, and reports shapes whose Visio data is not measured or not a valid BPMN combination.
No BPMN conformance claim and no vendor stencil is shipped or committed.

## What was measured

The mapping was measured on 2026-12-25 from a private drawing with eight Visio BPMN-stencil masters on eight pages (`test/corpus/`,
not committed): Task, Intermediate Event, Start Event, Expanded Sub-Process, Sequence Flow, Message Flow, Data Object and Group.
The Shape Data rows read by the mapping are:

- element and activity: `BpmnElementType`, `BpmnActivityType`, `BpmnTaskType`, `BpmnLoopType`, `BpmnSubProcessType`,
  `BpmnIsCollapsed`, `BpmnIsATransaction`, `BpmnAdHoc`, `BpmnIsForCompensation`, `BpmnBoundaryType`;
- events: `BpmnEventType`, `BpmnTriggerOrResult`, `BpmnTriggerOrResult_Start`, `BpmnTriggerOrResult_Start_NonInterrupting`,
  `BpmnTriggerOrResult_Intermediate`, `BpmnTriggerOrResult_Intermediate_NonInterrupting`, `BpmnTriggerOrResult_End`,
  `BpmnTriggerOrResult_End_Throwing`;
- connectors: `BpmnConnectingObjectType`, `BpmnConditionType`, `BpmnDirection`;
- common: `BpmnId`, `BpmnName`, `BpmnDocumentation`;
- artifacts: `BpmnArtifactType` (`Data Object`, `Group`, `Annotation`), `BpmnCollection`.

The public tests do not use that drawing or any vendor stencil. They draw plain shapes with `Engine::draw` and write the same Shape
Data rows with `Engine::edit` (the same rows a Visio BPMN shape inherits from its master), then check the mapped masters, exported
BPMN, one undo step and the reporting of unknown combinations.

## Mapping

`Engine::map_visio_bpmn(page)` maps one page in one undo step and returns `{page, shapes, connectors, unmapped, notes, changed}`.
`Engine::map_visio_bpmn_all()` does every page of the drawing in one undo step and returns `{pages, shapes, connectors, unmapped,
notes, changed}`. A shape is mapped when it is a page root shape (not a member of a Visio group) carrying a BPMN Shape Data row
and no existing LayoutCraft `BPMN_Type`/`BPMN_Id` row. A root group that is not in the ordinary shape list (a Visio BPMN container
such as an Expanded Sub-Process) is mapped once by its group root id; its children are decorations of the Visio master and are not
mapped as BPMN elements of their own. Shapes are replaced with `Engine::replace_shape`, so text, position, size, rotation, local
formatting and glued connectors follow; the mapping writes `BPMN_Id` (from `BpmnId`, else `Shape_<visio>` or `Flow_<visio>`),
`BPMN_Type` and `BPMN_Documentation` (from `BpmnDocumentation`) and refreshes default/conditional markers on sequence flows.

| Visio Shape Data | LayoutCraft BPMN master / rule |
| --- | --- |
| `BpmnElementType=Sub-Process`, `BpmnActivityType=Task` (or no Sub-Process master name) | Task of `BpmnTaskType`: `None`/`Abstract` -> None, `User`, `Service`, `Send`, `Receive`/`Instantiating Receive`, `Manual`, `Script`, `Business Rule`. |
| `BpmnLoopType` | `Standard` -> loop, `Parallel MultiInstance` -> parallel multi-instance, `Sequential MultiInstance` -> sequential multi-instance; `BpmnIsForCompensation=1` -> compensation when no loop repeats. |
| `BpmnSubProcessType=Reusable` or `Reference` | Call activity (with the same repetition/compensation marker). |
| `BpmnElementType=Sub-Process` otherwise | Embedded sub-process: transaction (`BpmnIsATransaction=1`), event sub-process (`BpmnBoundaryType=Event`), ad-hoc (`BpmnAdHoc=1`) or plain; `BpmnIsCollapsed=1` (or a collapsed master name) -> collapsed, otherwise expanded. A loop or compensation marker on an expanded sub-process is noted, because the expanded master cannot show it. |
| `BpmnElementType=Event` | `BpmnEventType=Start` -> start, `Start (Non-Interrupting)` -> non-interrupting start, `Intermediate (Throwing)` -> intermediate throw, `Intermediate (Non-Interrupting)` -> non-interrupting boundary, `Intermediate` -> boundary when the master name says boundary else intermediate catch, `End` -> end. The trigger comes from the matching `BpmnTriggerOrResult_*` row (falling back to `BpmnTriggerOrResult`); a trigger that is not a valid BPMN sign for that event position makes the shape unmapped. |
| `BpmnElementType=Gateway` | Exclusive, Inclusive, Parallel, Complex or Event-based from `BpmnGatewayType`/`BpmnGatewayKind` (not in the measured fixture) or the master name; a gateway whose kind is in neither is reported unmapped. |
| `BpmnElementType=Pool` / `Lane` | Pool / Lane, horizontal when the shape is wider than it is tall (these masters were not in the measured fixture; the rule is best effort). |
| `BpmnElementType=Artifact` | `BpmnArtifactType=Data Object` -> Data Object (collection when `BpmnCollection=1`), `Group` -> Group, `Annotation`/`Text Annotation` -> Text Annotation. |
| `BpmnConnectingObjectType` on a connector | `Sequence Flow` -> sequence flow, `Message Flow` -> message flow, `Association` -> association; `BpmnConditionType=Default` sets `BPMN_Default=true`, `Expression` adds a note that the condition text is not in the measured Shape Data and leaves `BPMN_Condition` empty. |

`changed` is false and no undo step is added when the page has no such shapes; a second call does nothing. Unknown element/activity/task/
artifact/connector values, invalid event triggers and gateways without a recognised kind are left untouched and listed in `unmapped`
with a plain reason. A shape whose replacement fails is reported there too. If an error aborts mapping, the engine rolls back every
change made by that call. When there are no Visio BPMN shapes at all, opening is unchanged.

## Collection flag on export

Mapping a Visio Data Object collection exposed that the BPMN export dropped the `isCollection` attribute of a data object. The page
export now writes `isCollection="true"` on the data object when its master is a collection, so a mapped collection survives export,
re-import and XPDL export.

## Hosts

- **App:** opening or dropping a `.vsdx` calls `map_visio_bpmn_all()` after `Engine::open`; the status line appends
  `Mapped N Visio BPMN shape(s) and M connector(s) to the BPMN stencil; K left as they are` (en/de/es), and the opened drawing's
  baseline is the mapped drawing. A drawing without Visio BPMN shapes opens as before.
- **MCP:** `open` calls `map_visio_bpmn_all()` after opening a `.vsdx` and appends the same counts to its result text. No new MCP
  tool is added; the tool count stays 135.
- **Engine:** `Engine::map_visio_bpmn(page)` and `Engine::map_visio_bpmn_all()`; the return value is JSON as above.

## Tests

- `cargo test -p layoutcraft-engine --test visio_bpmn`: a self-authored Visio BPMN page (task with loop and documentation, collapsed
  sub-process with parallel multi-instance, compensation service task, message start, non-interrupting boundary timer, terminate end,
  event-based gateway, data object collection, default sequence flow) maps in one undo step, exports, reads back with the expected
  kinds/flags and undoes cleanly; unmeasured/invalid shapes are left untouched and reported; a page with no Visio BPMN rows changes
  nothing; a private-corpus test (behind `cfg(private_fixtures)`) maps the eight-page BPMN-masters drawing (6 shapes, 2 connectors,
  one undo step) and exports each shape page as BPMN.
- App frame test `opening_a_visio_bpmn_stencil_drawing_maps_it_to_the_bpmn_stencil`; MCP test
  `a_visio_bpmn_stencil_drawing_is_mapped_when_opened`.

## Limits

- Only the measured Visio BPMN-stencil Shape Data is carried. Gateways, pools, lanes and associations were not in the measured
  fixture: they map from the row names or master names above and are reported unmapped when neither identifies them.
- Conditions on conditional sequence flows are noted as not carried (no condition text is in the measured Shape Data);
  `BpmnDirection`, `BpmnName`, `BpmnState`, `BpmnText`, `BpmnCategoryRef` and `BpmnEventDetailType` are not mapped.
- A Visio BPMN shape that is a group root is replaced as one shape: its decorative child shapes are dropped and connectors glued to
  a child shape are not reattached (connectors glued to the root shape follow through `replace_shape`).
- The mapping is automatic when a `.vsdx` is opened in the app or MCP; there is no separate dialog or command to run it on a page
  later. Not tried by hand in Visio or with an Orbus/Trisotech stencil; only the measured private drawing and self-authored public
  fixtures were used. `.bpm` remains read-only (native `.bpm` writing is out of scope).
