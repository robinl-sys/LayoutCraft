# 114. BPSim Scenario calendars (SIM-42 seventh slice, SIM-42 complete)

Status: seventh and final SIM-42 slice built 2026-12-25 in the simulation loop on the rolling branch `loop/2026-12-25` (PR #389):
named calendar definitions map to and from BPSim `Scenario/Calendar` iCalendar elements, and `.bpm`/standalone imports apply them
to the model's calendar definitions. Engine in `rust/layoutcraft-engine/src/bpsim.rs` and `.bpm` import in `bpmn.rs`; tests in
`tests/bpsim.rs`; MCP `import_bpsim` description and summary updated (still 144 tools). No app locale change. **SIM-42 is complete**
with the documented limits below. Attribution and provenance as in [108](108-simulation-bpsim.md): schemas read from the CC BY 3.0
BusinessProcessSimulation/BPSim repository, no schema file committed, no BPSim conformance claim.

## What is built

- **Writer:** when the model has named calendar definitions (`BpmnMeta.calendars`), `Engine::export_bpsim` writes one
  `<Calendar id="..." name="...">` element in every Scenario (after the ElementParameters, in schema order). The element text is an
  iCalendar VCALENDAR with one VEVENT: `UID` (calendar id), `SUMMARY` (name), optional `DESCRIPTION` (calendar description), a fixed
  anchor `DTSTART:20240101T000000`/`DTEND:20240102T000000`, and `X-LAYOUTCRAFT-AVAILABILITY` holding the LayoutCraft availability text
  (for example `Mo-Fr 08:00-17:00; Holidays 2026-12-25`), with iCalendar escaping of backslash, newline, comma and semicolon. Export notes
  say that named calendar definitions are exported this way and that iCalendar VEVENT recurrence rules are not converted; when a default
  calendar is set, a note says the default calendar (a LayoutCraft setting) is not represented in BPSim; the performer note now says
  per-performer calendar references are not represented either.
- **Parser (`bpsim::parse_bpsim`):** `BpsimScenario.calendars` gains `BpsimCalendar { id, name, description, availability }`. A
  `Calendar` element's iCalendar text is unfolded (continuation lines starting with a space or tab) and its VEVENT properties read:
  `X-LAYOUTCRAFT-AVAILABILITY` supplies the availability text; if it is absent, no availability is mapped and the note says
  `Calendar "..." is not mapped: it has no LayoutCraft availability text (X-LAYOUTCRAFT-AVAILABILITY) and iCalendar VEVENT rules are not
  converted.` (so a plain text or foreign iCalendar calendar is reported, not silently dropped). The name comes from the element's
  `name` attribute, else the VEVENT `SUMMARY`, else `Calendar N`; `id` and `description` come from the element attribute and the VEVENT
  `DESCRIPTION`. Availability is validated with `layoutcraft_sim::Calendar::parse`; invalid text is noted and skipped. A VEVENT-less
  calendar is still read when it carries the property, with a note.
- **Import (`.bpm` and standalone engine/app/MCP):** `bpsim_parts_import` takes the first Scenario's calendars (later scenarios with
  different calendars are noted and ignored); `apply_bpsim_calendars_to_meta` updates an existing calendar matched by id or by name
  (without case) with the availability and a non-empty description, or creates a new calendar definition (same id when valid and
  unused, else `cal_N`; unique name with ` (2)` when needed; description sanitised/cut; validation; creation note). The standalone JSON
  summary gains a `calendars` list of names touched. The MCP `import_bpsim` description mentions calendars and the summary field.
- **Locales and app:** no new user-facing app text this slice (the Import BPSim... button and status line already exist from
  [112](112-simulation-bpsim-import-app-mcp.md)).

## Tests

- `cargo test -p layoutcraft-engine --test bpsim`: 10 tests pass. New
  `bpsim_round_trip_keeps_calendar_definitions` defines `Day shift` (description "Office hours", availability
  `Mo-Fr 08:00-17:00; Holidays 2026-12-25`), sets it as default, exports BPSim 2.0 and checks the `<Calendar>` element, VCALENDAR text
  and escaped `X-LAYOUTCRAFT-AVAILABILITY`, the calendar/default export notes, parsing back equal id/name/description/availability with
  no calendar unmapped note; imports into a drawing that already has a `Day shift` calendar (same id updated, no duplicate, summary
  `calendars: ["Day shift"]`) and into a fresh drawing (created with the exported id/name/description/availability and the creation
  note).
- `layoutcraft-engine --lib` 122, engine simulation 19 + performers 3, layoutcraft-bpmn `bizagi` 11, engine `bizagi_import` 2, sim 89,
  MCP 54, app 449 + 1 + 5, enginetext 3; wasm checks for sim and engine, `cargo xtask provenance` (1281 files), `cargo xtask notices --check`,
  locale parity (2644 keys each) and `git diff --check` pass.

## Limits and what remains (SIM-42 complete)

- Calendar mapping is LayoutCraft's subset: the availability text travels in `X-LAYOUTCRAFT-AVAILABILITY` inside a structurally valid
  iCalendar VEVENT; iCalendar RRULE/FREQ/BYDAY events from other tools are not converted to LayoutCraft availability text and are
  reported as not mapped. Per-performer calendar references and the model default calendar are not represented in BPSim; calendar
  definitions are global (first Scenario's calendars used when several differ).
- The rest of SIM-42 stays as documented in [108](108-simulation-bpsim.md) to [113](113-simulation-bpsim-resource-settings.md): no BPSim
  conformance claim; BPSim embedded in a BPMN `relationship` extension is not read; `.bpm` writing stays out of scope; resource
  kinds/descriptions are not represented and UnitCost uses the hourly cost number directly; complex `SIM_Resource` requirements and
  `SIM_LoopCount`/`SIM_StartDate` are not exported; nothing was checked against an XSD validator or Bizagi Modeler's stored results and
  nothing was tried by hand in a release build.
- With this slice **SIM-42 is complete**. The only item left in the loop queue is the animated live run that remains of SIM-41 (canvas
  animation), which `docs/81-bpmn-loop.md` says waits for maintainer design approval before it is loopable.
