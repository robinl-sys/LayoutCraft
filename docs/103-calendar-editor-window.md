# 103. Simulation calendar editor window (SIM-31 fourth slice, SIM-31 complete)

Status: fourth and final SIM-31 slice built 2026-12-25 in the simulation loop: the Process > **Calendars** window with named calendar
definitions, a default calendar choice and the resource availability matrix, plus engine methods for one-step performer calendar
assignments. App window in `rust/layoutcraft-app/src/bpmn_calendars_ui.rs`, ribbon command `bpmnCalendars`, engine methods in
`rust/layoutcraft-engine/src/bpmn_calendars_engine.rs`, en/de/es labels. No new MCP tool (tool count stays **139**). This is LayoutCraft's
own product definition, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.
**SIM-31 is complete** with the documented limits below.

## What is built

- **Process > Calendars command:** the Process tab's Verify group has a **Calendars** command (id `bpmnCalendars`, next to Performers) in the
  native and web ribbon; it opens the **BPMN Calendars** window. Opening, editing and closing the window never changes the drawing except
  through the accepted calendar operations, each of which is one undo step.
- **Definitions list and form:** the window reads `Engine::bpmn_calendars_page` and `Engine::bpmn_performers_page` and shows:
  - the default line ("Default calendar: Name" or "Default: none (blank calendars are 24/7)");
  - a list of calendar definitions (`name — availability`, with a localized "(default)" tag on the default one);
  - **New calendar** and **Delete calendar** buttons (Delete enabled when one is selected; deleting clears the default and matching
    performer references as in the engine);
  - a form for the selected or new calendar: Name, Description, Availability text (with a localized example hint), a **Default calendar**
    checkbox for a saved calendar (toggling it sets or clears the default immediately, one undo step; disabled with an explanation before
    the calendar is saved) and **Save calendar** (one undo step; the saved calendar stays selected and the window confirms the name).
- **Resource availability matrix:** every performer definition gets a row with its name and a calendar choice: **Use default (Name)** or
  **24/7 (no calendar)** when the choice is blank, or one of the named calendar definitions. A performer whose calendar is custom inline
  availability text is shown as "Custom: text" and left untouched unless changed; the matrix only assigns named definitions or blank.
  **Save assignments** sends only the rows that changed through `Engine::set_bpmn_performer_calendars` in one metadata write (one undo
  step; "No changes to save." when nothing changed), and a selected definition is stored by its id. The window refreshes when the engine
  revision or page changes (undo, redo, the Performers window, MCP) and clears its status line on refresh.
- **Engine assignment operations:** `set_bpmn_performer_calendar(performer, Option<calendar>)` for one performer and
  `set_bpmn_performer_calendars(&[(performer, Option<calendar>)])` for the matrix. Each accepts performer id or name and calendar
  definition id or name; empty/None clears the calendar so the performer falls back to the default (or 24/7). Unknown performers or
  calendars and a performer named twice in one batch are refused and change nothing; assigning the same calendar through its id or name
  does not add an undo step; all accepted changes are one metadata write / undo step.
- **Wording and accessibility:** all new labels are in English, German and Spanish (2572 keys each); buttons and the checkbox have plain
  text names and the window works by keyboard like the other windows. Errors and status messages use the engine's own messages.

## Tests

- `layoutcraft-engine/tests/bpmn_performers.rs` now has 3 tests; the new
  `calendar_definitions_and_performer_assignments_are_one_undo_step_each` checks definition/default undo steps, batch matrix assignments in
  one undo step storing ids, refusal of unknown calendars/performers and duplicate performers with unchanged revision, same-calendar
  assignment adding no undo step, clearing, renaming a calendar updating old name references while id references stay, and deleting a
  calendar clearing the default and matching references.
- `layoutcraft-app`: the full suite passes **445 + 1 + 5** tests, including the new
  `process_calendars_window_defines_defaults_assigns_and_removes_calendars_in_one_undo_step` frame test: opens from `Action::BpmnCalendars`,
  checks the title, empty list and 24/7 default line; defines a Doctor performer (window reloads and lists it); saves `Day shift` from the
  form (one undo step, confirmation text), toggles **Default calendar** (one undo step, default line updated), changes the matrix choice
  and clicks **Save assignments** (one undo step, performer stores the calendar id), clicks **Delete calendar** (one undo step, list empty,
  default and performer reference cleared). The ribbon tests still pass with `bpmnCalendars` in the expected command list.
- `cargo test -p layoutcraft-sim`: unchanged 89 tests pass.
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 17 simulation + 3 performer tests pass.
- `cargo test -p layoutcraft-mcp`: 52 tests pass (tool list still 139).
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets match (2572 keys each).

## Limits and what remains

- Time zones, daylight saving, recurrence end dates/counts, last-day/nth-weekday rules and partial holiday or extra open exceptions are not
  built; calendars repeat from the Level 4 start date/time as before (`SIM_StartDate` is still set through Shape Data, not in this window).
- Calendar definitions live in the model metadata (model JSON/`.vsdx`), not in `.bpmn` resource roots. The matrix assigns named
  definitions only; custom inline availability text is still edited in the Performers window calendar field or MCP, and a definition's
  description is shown/edited here but not in simulation results. Deleting a calendar clears references instead of refusing.
- The window was driven by the app frame test, not clicked by hand in a release build, and nothing was compared with Bizagi Modeler. SIM-31
  is complete; next in the simulation queue: SIM-40 scenarios/replications/what-if, SIM-41 live/read-only simulation view, SIM-42 BPSim,
  SIM-44 Excel export and pre-run check.
