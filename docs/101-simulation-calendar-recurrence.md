# 101. Simulation calendar start date, recurrence and holidays (SIM-31 second slice)

Status: second slice of SIM-31 (Level 4 calendar analysis) built 2026-12-25 in the simulation loop: a simulation start date and time
(`SIM_StartDate`), daily/monthly/yearly open rules and closed holiday dates in the calendar text. Engine core in
`rust/layoutcraft-sim/src/calendar.rs` and `level2.rs`, engine glue in `layoutcraft-engine/src/simulation.rs`, MCP assertions. No app
source or UI text changed this slice (the Performers window calendar field already accepts the extended text and `SIM_StartDate` is a Shape
Data row like `SIM_Resource`). No new MCP tool (tool count stays 135). This is LayoutCraft's own product definition, not BPMN execution
semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Simulation start date and time:** `SimulationStart` (in `layoutcraft-sim`) holds a Gregorian date and minute of day. The default start
  is **Monday 2024-01-01 00:00**, which keeps the first slice's Monday-00:00 weekly origin. `Parameters.simulation_start` can be set from
  `SIM_StartDate` on a top-level start event (`YYYY-MM-DD HH:MM`, `YYYY-MM-DDTHH:MM` or `YYYY-MM-DD` for midnight; years 1900 to 9999,
  real calendar dates including leap years, time 00:00 to 23:59). Invalid dates are `invalid-parameter` findings naming the shape; two
  start events giving different start dates are refused; no row means the default. `SIM_StartDate` is used by Level 4 (`calendars`) only;
  Levels 1 to 3 report it as an unused-parameter note.
- **Calendar text extended (still one `calendar` text on the performer definition):**
  - weekly day clauses as before (`Mo-Fr 08:00-17:00`, `Mo,We,Fr 09:00-15:00`, `Fr-Mo 08:00-09:00`); an optional `Weekly` keyword is
    accepted;
  - `Daily 08:00-17:00` (or several ranges separated by `,`) opens every day;
  - `Monthly 1,15 09:00-17:00` or `Monthly 1-5 09:00-12:00` opens on those days of each month (day numbers 1 to 31; a day a month does
    not have simply does not occur that month);
  - `Yearly 12-25 00:00-24:00` or `Yearly 01-01,12-25 09:00-17:00` opens on those month-day dates every year (leap day `02-29` only in
    leap years);
  - `Holidays 2026-12-25, 2026-12-26` (also `Holiday` or `Closed`) closes whole dates; `Holidays 12-25` closes that month-day every year.
    Closed days override every open rule for that date.
  Times stay `HH:MM-HH:MM` within one day (start included, end excluded, `24:00` allowed as end), overlapping ranges are merged, and a
  calendar must have at least one open rule. `Calendar::parse` keeps the trimmed text for display; `intervals_on_date(year, month, day)`
  gives that date's open intervals; `Calendar::intervals()` remains the weekly clauses.
- **How dates meet simulated time:** minute 0 is the simulation start date/time. A weekly or daily interval is written in local weekday and
  time-of-day and is mapped to simulated minutes through the start date, so starting Friday 2024-01-05 16:00 makes the first open minute
  Friday 16:00 (minute 0) and the next weekly opening Monday 08:00 (minute 3840). Monthly and yearly rules match the local calendar date of
  each simulated minute; holidays match the local date exactly (or month-day every year). Level 4 queueing, internal calendar wake-ups,
  common open periods for several held resources, work progress, wall-clock activity/timer times, `busy_time` (common open minutes times
  units), `available_time` (open minutes up to the horizon times capacity) and utilisation all use the anchored date and all open rules;
  the rest of Level 4 is unchanged. A requirement combination whose calendars have no common open minute within 28 years (about the
  weekday/leap recurrence span checked at validation) is refused with the "calendars ... never overlap" finding.
- **Hosts:** no new controls or labels: the Performers window's calendar text field accepts the clauses, and `SIM_StartDate` is written
  through Shape Data (Shape Data window or MCP `set_shape_data`). Engine `simulate_page` and MCP `simulate_page` level `calendars` read the
  row and apply it; JSON results, CSV and the resource tabs keep their shapes (`calendar` shows the text as written, `availableTime`/
  `Available` and the other time fields reflect the dates). The start date itself is not repeated in the JSON results or window yet.

## Tests

- `layoutcraft-sim/src/calendar.rs` unit tests (4): weekday boundaries and next openings as before; multiple ranges, wrapping days and
  merged overlaps; daily, monthly and yearly rules plus whole-day/month-day holidays with `SimulationStart` shifts, invalid start dates;
  plain errors for empty text, unknown days, bad times, reversed ranges, monthly days outside 1..31, impossible month/day dates and
  holiday dates.
- `layoutcraft-sim/tests/level4.rs` (7 tests): the first-slice 24/7, business-hours, weekend, queueing, intersecting calendars, disjoint
  refusal and boundary-timer fixtures; a Friday 2024-01-05 16:00 start with `Mo-Fr 08:00-17:00` works 60 minutes Friday and 60 Monday
  (makespan 3900, service 3900, available/busy 120); a Monday 2024-01-01 holiday delays a 60-minute task to Tuesday 08:00 (wait 1920,
  makespan 1980); `Monthly 15 09:00-17:00` waits to Monday 2024-01-15 09:00 (makespan 20760) and `Yearly 01-02 09:00-12:00` to Tuesday
  2024-01-02 09:00 (makespan 2040); two yearly calendars on different dates (01-01 and 12-25) are refused with "never overlap".
- `cargo test -p layoutcraft-sim`: 89 tests pass (16 unit, 5 event matching, 33 Level 1, 18 Level 2, 10 Level 3, 7 Level 4).
- `cargo test -p layoutcraft-engine --test simulation --test bpmn_performers`: 16 simulation + 2 performer tests pass; the new
  `calendar_analysis_reads_start_date_holidays_and_rejects_a_bad_date` test stores `Mo-Fr 08:00-17:00; Holidays 2024-01-08`, sets
  `SIM_StartDate` to `2024-01-05 16:00` and `SIM_Duration` to `2 h`, gets makespan 5340, available/busy 120/120 and the calendar text,
  checks Level 3 reports `SIM_StartDate` as an unused-parameter note on the start shape, and checks an invalid date is an
  `invalid-parameter` finding naming the start shape.
- `cargo test -p layoutcraft-mcp simulate_page_runs_from_shape_data_and_changes_nothing`: passes; it adds the dated calendar run through
  `set_shape_data` (`SIM_TriggerCount` 1, `SIM_Duration` 2 h, `SIM_StartDate` `2024-01-05 16:00`), updates the doctor calendar with the
  holiday, checks makespan 5340, total wait 0, available/busy 120, utilisation 100%, calendar text and unchanged revision, and checks a bad
  start date is an `invalid-parameter` error naming the start shape.
- `cargo test -p layoutcraft-app`: the full suite still passes (444 + 1 + 5 tests) with the changed engine and simulation crate; no app
  source or locale file changed this slice.
- `cargo check -p layoutcraft-sim --target wasm32-unknown-unknown --offline`, `cargo xtask provenance` and `cargo xtask notices --check`
  pass; locale key sets are unchanged (2545 keys each).

## Limits and what remains of SIM-31

- Weekly, daily, monthly and yearly rules repeat indefinitely from the start date: there is no recurrence end date or occurrence count,
  no "last day of month" or "nth weekday" form, no time zone or daylight saving, and holidays only close whole days (no partial holiday or
  extra open exception).
- The start date is a Shape Data row on a start event, not a field in the Process > Simulate window, and it is not repeated in the JSON
  results or CSV; the window has no parameter or calendar editor yet.
- Named calendar definitions with a model-wide list and a default calendar fallback when a resource leaves its calendar blank were
  added in [102](102-simulation-calendar-definitions.md); a calendar editor window remains for the next SIM-31 slice. The overlap validation checks 28 years from the start; no BPSim iCalendar
  import/export is built.
- Not tried by hand in the app (no release build opened) and not compared with Bizagi Modeler.
