# 102. Simulation named calendar definitions and default calendar (SIM-31 third slice)

Status: third slice of SIM-31 (Level 4 calendar analysis) built 2026-12-25 in the simulation loop: model-wide named calendar definitions,
performer references by calendar id/name and a default calendar fallback when a performer's calendar is blank, with four MCP tools
(`get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar`, `set_bpmn_default_calendar`). Engine model and glue in
`rust/layoutcraft-engine/src/bpmn_calendars.rs`, `bpmn_calendars_engine.rs`, `bpmn_docs.rs` and `simulation.rs`; MCP handlers and oracle
list in `layoutcraft-mcp`. No app source or UI text changed this slice (the Performers calendar field can already hold a calendar id or
name; a calendar editor window is the next slice). Tool count is now **139**. This is LayoutCraft's own product definition, not BPMN
execution semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Calendar definitions in the model metadata:** `CalendarDef { id, name, description, availability }` lives in `BpmnMeta.calendars`
  (`layoutcraft/bpmn-metadata.json`, carried in model JSON and `.vsdx` like the documentation and performer metadata);
  `BpmnMeta.default_calendar` holds the id of the default calendar or None. Validation requires a valid id, a non-empty unique name (without
  case), an optional description and availability text accepted by `Calendar::parse` (weekly, daily, monthly, yearly, holidays); default
  must name a defined calendar; ids and names are unique. Old files without these fields behave as no definitions and no default.
- **Resolution for Level 4 runs:** for each performer definition, `calendar` is resolved in this order:
  1. a non-empty `calendar` equal to a calendar definition's **id** or its **name** (without case) uses that definition's availability;
  2. otherwise a non-empty `calendar` is parsed as inline availability text (the first two slices' behavior); text that is neither a
     defined calendar nor valid availability is an `invalid-parameter` finding naming the performer;
  3. a blank or absent performer `calendar` uses the **default calendar's** availability when a default is set;
  4. with no default it is available 24/7.
  Level 3 still ignores all calendars and the default. `ResourceResult.calendar` shows the resolved availability text (inline, named or
  default), `availableTime`/busy/idle/utilisation and all other Level 4 time rules are unchanged. A rule change to a definition or a new
  default takes effect on the next run; editing metadata is one undo step and a refused call changes nothing.
- **Editing operations (`Engine::...`):**
  - `bpmn_calendars_page()` / `bpmn_calendars_json()` return `{ definitions: [{ id, name, description, availability }], defaultCalendar }`;
  - `define_bpmn_calendar(spec)` adds a definition with a generated id (`cal_1`, `cal_2`, ...) or updates one by `id`; `name`,
    `availability` and optional `description` are validated, names are unique without case; renaming a definition updates performer
    `calendar` references that used the old name (references by id keep working); one undo step; returns the stored definition JSON;
  - `remove_bpmn_calendar(key)` removes by id or name, clears the default when it was that calendar and clears performer `calendar`
    references that name it by id or name (those performers then fall back to the default, or 24/7 if none); one undo step; returns the
    removed name;
  - `set_bpmn_default_calendar(key)` sets the default by id or name; an empty key clears it; one undo step; an unknown key is refused.
- **MCP tools (new, 139 in all; oracle `tools-list.json` and the count test updated):**
  - `get_bpmn_calendars` reads `{definitions, defaultCalendar}` and changes nothing;
  - `define_bpmn_calendar` takes `name`, `availability`, optional `id` or `description` and returns the stored definition;
  - `delete_bpmn_calendar` takes `calendar` (id or name) and returns `removed <name>`;
  - `set_bpmn_default_calendar` takes `calendar` (id or name; empty string clears) and returns `ok`.
  All accept `expectedRevision` like the other tools. `get_bpmn_performers` continues to show each performer's `calendar` string
  (a definition id/name or inline availability).
- **No window or locale change:** editing calendar definitions is through MCP or the engine for now; `SIM_StartDate` and the Performers
  calendar field continue to work as before.

## Tests

- `layoutcraft-engine/src/bpmn_calendars.rs` unit test: validation and `from_spec` (generated id, JSON fields, invalid availability/empty
  availability refused, bad id/name refused, update keeps id).
- `cargo test -p layoutcraft-sim`: unchanged 89 tests pass.
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 17 simulation + 2 performer tests pass. The new
  `named_calendars_and_the_default_calendar_resolve_for_level_4` test defines `Day shift` (`Mo-Fr 08:00-17:00`) and `Night shift`
  (`Daily 18:00-23:00`), refuses duplicate names and bad availability, checks `bpmn_calendars_json` lists two definitions, has Doctor name
  `"day shift"` and gets makespan 1980 / calendar `Mo-Fr 08:00-17:00` / available 600; clears the performer calendar, sets default
  `Day shift` and gets the same 1980; switches default to `Night shift` and gets makespan 2820, total wait 1080 and available/busy 600
  with calendar `Daily 18:00-23:00`; references the calendar by id and gets 1980; clears default and reference and gets 24/7 makespan 600
  with calendar None.
- `cargo test -p layoutcraft-mcp`: 52 tests pass (one more than before), including the new `bpmn_calendars_work_over_mcp` (empty list;
  define day/night calendars; duplicate name, invalid availability, missing availability and unknown default refused with unchanged
  revision; set default by name; define Doctor naming `Day shift`; update day shift with a holiday; delete the default and check it clears
  default and the performer reference; set default to Night shift and clear with empty text; unknown delete and non-text default refused)
  and the tool list count now 139.
- `cargo test -p layoutcraft-app`: the full suite still passes (444 + 1 + 5) with the changed engine; no app source or locale changed.
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets are unchanged (2545 keys each).

## Limits and what remains of SIM-31

- There is no calendar editor window in the app yet: MCP or the engine defines calendars, assigns a calendar id/name in the Performers
  calendar field or sets the default. The next SIM-31 slice is the calendar editor (list, form, default choice and performer matrix).
- Calendar definitions are not written to `.bpmn` resource roots (metadata/model JSON/`.vsdx` only); no time zone, daylight saving,
  recurrence end/count, last-day/nth-weekday, partial holiday or extra open exception. Deleting a calendar clears performer references
  rather than refusing; renaming by id leaves id references intact and updates old name references.
- Named references take precedence over inline text when a performer's `calendar` equals a definition id or name; a calendar definition's
  description is listed by `get_bpmn_calendars` only, not shown in simulation results.
- Not tried by hand in the app (no release build opened) and not compared with Bizagi Modeler. BPSim iCalendar import/export is not built.
