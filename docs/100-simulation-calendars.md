# 100. Simulation resource calendars (SIM-31 first slice, Level 4)

Status: first slice of SIM-31 (Level 4 calendar analysis) built 2026-12-25 in the simulation loop: per-resource weekly availability
calendars, 24/7 default, queueing and work skipping closed periods, and Level 4 results with available time and calendar text. Engine core
in `rust/layoutcraft-sim/src/calendar.rs` and `level2.rs`, engine glue in `layoutcraft-engine/src/simulation.rs`, the Performers resource
definition in `layoutcraft-engine/src/bpmn_performers.rs`, the Process > Simulate and Performers windows, en/de/es labels and MCP.
No new MCP tool (tool count stays 135). This is LayoutCraft's own product definition of simulation calendars, not BPMN execution
semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Calendar text:** a repeating weekly availability pattern written in clauses separated by `;`. Each clause has a day list and one or
  more time ranges: `Mo-Fr 08:00-17:00`, `Mo-Fr 08:00-12:00,13:00-17:00; Sa 09:00-12:00`, or `Mo,We,Fr 09:00-15:00`. Days are `Mo`,
  `Tu`, `We`, `Th`, `Fr`, `Sa`, `Su` (case-insensitive; short and full English names are accepted), a `-` range includes both ends and
  wraps around the week (`Fr-Mo`), and a day list uses `,`. A time range is `HH:MM-HH:MM` within one day, start included and end
  excluded; `24:00` is allowed as an end and an end must be after the start (no range crosses midnight inside one day). Overlapping or
  touching ranges are merged. Empty text, unknown days, bad times, reversed ranges and a calendar with no open time are refused with a
  plain error.
- **Time origin:** a calendar repeats every week in simulated minutes: minute 0 is **Monday 00:00**, a day is 1440 minutes and a week is
  10080 minutes. There is no start date, holiday list, time zone, daylight saving or monthly/annual recurrence in this slice.
- **24/7 default:** a resource without a calendar is available all the time; Level 4 results then match Level 3. Level 3 (`resources`)
  always assumes 24/7 availability even when a performer has a calendar; only Level 4 (`calendars`) applies calendars.
- **Storage and validation:** the optional `calendar` text lives on the Performer definition (`PerformerDef.calendar`, JSON camelCase
  `calendar`, kept in metadata/model JSON/`.vsdx` like the other resource settings). An invalid calendar is refused when the performer is
  defined; the Performers window has a "Calendar (weekly availability)" field with an example hint, and MCP `define_bpmn_performer` accepts
  `calendar` (empty/null clears it). A resource requirement whose only capacity-feasible combinations have calendars that never overlap in
  the week is refused with a finding (the activity could never work).
- **Queueing and acquisition at Level 4:** a ready activity acquires its requirement combination only when every chosen resource is open
  at that moment. If the front queued activity is waiting for a closed resource, an internal calendar wake-up is scheduled at the earliest
  next opening among the closed options it asks for; the shared FIFO order and all-or-nothing acquisition rules of Level 3 are unchanged.
  Waiting time (activity and resource) is wall-clock: a token arriving at Monday 00:00 for a Monday 08:00 opening waits 480 minutes.
- **Work through calendars:** while an activity holds several resources, work progresses only during minutes in which **all** held
  resources are open together (the intersection of their weekly calendars). Service time is work time: a 10-hour task starting Monday
  08:00 on an 08:00-17:00 calendar works Monday 08:00-17:00 (540 minutes) and Tuesday 08:00-09:00 (60 minutes), finishing Tuesday 09:00
  (minute 1980). The activity's `wait` remains arrival-to-acquisition; its `service` and `throughput` statistics are **wall-clock**
  minutes from service start to finish or interruption, so they include closed pauses. Timer boundary events and event sub-process timers
  keep wall-clock time and can fire during a closed period (the host is interrupted and its resources released at that time).
- **Resource time and results:** `busy_time` counts only working minutes (minutes common to all held resources open together) times the
  held units; `available_time` is the open minutes of the resource from 0 up to the run horizon times its capacity (or `horizon *
  capacity` without a calendar); `idle_time` is `available_time - busy_time` (not below 0); `utilization` is `busy_time /
  available_time * 100` (0 when no time was available). The horizon is the latest event the run actually processed; cancelled or stale
  activity finishes left in the queue are not counted. `ResourceResult` gains `available_time` and `calendar` (the text, or None for
  24/7); JSON adds `availableTime` and `calendar`; CSV adds `Available` and `Calendar` columns; the Process > Simulate resource table
  adds an Available column and a resource tab shows the Calendar (or "24/7 (no calendar)") and Available time.
- **Level 4 hosts:** `SimulationLevel::Calendars` (`SimulationOptions::calendars()`), engine JSON level `"calendars"`, Process > Simulate
  level strip **4 Calendars** (the same results area, resource tabs and CSV, with level `calendars`) and MCP `simulate_page` level
  `"calendars"`. `simulate_level4` / `simulate_level4_processes` return the Level 3 result shape under calendars. No new Shape Data rows
  or tools.

## Tests

- `layoutcraft-sim/src/calendar.rs` unit tests (3): weekday boundaries, closed nights and weekends, next opening, open minutes over a
  day/week, advancing 10 work hours from Monday 08:00 to Tuesday 09:00 and from Friday 16:00 to Monday 17:00; multiple ranges with a
  lunch break, merged overlaps, wrapping day ranges and `00:00-24:00`; plain errors for empty, unknown day, bad time, reversed range and
  no-open-time calendars.
- `layoutcraft-sim/tests/level4.rs` (5 tests): no calendar runs 24/7 at Level 4 (available 10, busy 10, calendar None); a 10-hour task on
  `Mo-Fr 08:00-17:00` waits 480, makespan 1980, service wall-clock 1500, busy 600, available 600, utilisation 100%, and a Friday 16:00
  2-hour task finishes Monday 09:00 (10620) with available 660 and busy 120; two queued 10-hour tokens give waits 480 and 1980 (sum
  2460), makespan 3480, available/busy 1200 and utilisation 100%; Doctor (08:00-17:00) with Room (09:00-17:00) waits 540, makespan
  2100, Doctor available 720 / busy 600 / rank 2, Room available 600 / busy 600 / rank 1, while disjoint calendars are refused with
  "never overlap" and Level 3 ignores calendars; a boundary timer keeps wall-clock time while service pauses overnight (fires at 1380,
  busy 540 of available 540).
- `cargo test -p layoutcraft-sim`: 86 tests pass (15 unit, 5 event matching, 33 Level 1, 18 Level 2, 10 Level 3, 5 Level 4).
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 15 simulation + 2 performer tests pass; the new
  `calendar_analysis_uses_the_performer_calendar_and_level_3_ignores_it` test stores a calendar on a performer (and refuses a bad one),
  checks Level 3 makespan 600 with no calendar effect, then Level 4 makespan 1980, total wait 480, service 1500, available/busy 600,
  calendar text, JSON level `calendars`, `availableTime`, `calendar` and `totalWait`.
- `cargo test -p layoutcraft-mcp simulate_page_runs_from_shape_data_and_changes_nothing`: passes; Doctor is defined with
  `Mo-Fr 08:00-17:00` and checked in the definition JSON, and a Level 4 run with three 5-minute tokens checks makespan 495, total wait
  1455, available/busy 15, idle 0, utilisation 100%, cost total 31, calendar text and the unchanged drawing revision.
- The app frame test `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape` now also sets the Doctor
  calendar, switches to **4 Calendars**, checks total waiting 1950, the CSV summary row (`calendars,...485,500,492.5,1970,500,5.59,1950`),
  the Available column, the Calendar column and the calendar text.
- `cargo test -p layoutcraft-app`: 444 + 1 + 5 tests pass after the simulation window, Performers window and locale changes.
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets match (2545 keys each).

## Limits and what remains of SIM-31

- The first slice was weekly repeating availability from Monday 00:00 only; the second slice
  ([101](101-simulation-calendar-recurrence.md)) adds `SIM_StartDate`, daily/monthly/yearly clauses and whole-day holidays. Time zones,
  daylight saving and recurrence end/count remain open; named calendar definitions and default fallback were added in
  [102](102-simulation-calendar-definitions.md).
- Service progress pauses whenever any held resource is closed; activity `service`/`throughput` stay wall-clock elapsed time while
  `busy_time` counts only working minutes. A resource is held (not re-queued) across closed periods while its activity is paused.
- Calendars live on performer definitions only; there is no calendar editor window, no calendar shape or per-activity calendar, and
  unlimited-capacity activities (no resource) are unaffected. There is no separate working-time calendar on the run or on timers.
- BPSim iCalendar import/export is not built; calendar text is LayoutCraft's own syntax. The window has no seed field, parameter editor or
  saved scenarios; time stays simulated minutes with no currency unit. Calendars are not yet compared with Bizagi Modeler by hand.
- Not tried by hand in the app (no release build opened); the window was driven by the app frame test. Next in the simulation queue:
  SIM-40 scenarios/replications/what-if, SIM-41 live view, SIM-42 BPSim, SIM-44 Excel export and pre-run check.
