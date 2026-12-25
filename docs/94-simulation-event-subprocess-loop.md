# 94. Simulation event sub-process and standard loop (SIM-23 third slice)

Status: third and final slice of SIM-23 built 2026-12-25 in the simulation loop: top-level timer event sub-processes and
`SIM_LoopCount` standard loops. Engine core in `rust/layoutcraft-sim`, read from `SIM_*` Shape Data by `Engine::simulate_page`;
`SIM_LoopCount` is added to the known Shape Data rows. No new MCP tool and no change to the MCP tool count (135). This is LayoutCraft's
own product definition of simulation, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded
sample.

## What is built

- **Standard loop (`graph.rs`, `level1.rs`, `level2.rs`):** an activity with a standard loop marker is simulated instead of refused.
  Its loop count comes from `SIM_LoopCount` on the activity (whole number at least 1; required for every standard-loop activity; refused
  on an activity without a standard loop marker). The BPMN loop condition is not evaluated; `SIM_LoopCount` is the product rule.
  - Level 1: each token entering the activity counts `SIM_LoopCount` visits (executions) of the activity; the token still leaves once
    along the outgoing flows and the flow/end counts do not multiply. Extra iterations count toward the per-token step limit.
  - Level 2: each of the `SIM_LoopCount` iterations samples the activity duration independently and the service time is their sum; the
    activity's `tokens` is the number of token entries (one per token) and its `service`/`throughput` statistics are the total time of
    all iterations. A timer boundary on the same activity is scheduled from the arrival time as before, so it can interrupt the whole
    loop.
  - Multi-instance markers are still refused. A standard loop on an expanded sub-process with content is refused (only tasks, call
    activities and empty embedded sub-processes loop). Standard loops are handled at both Levels 1 and 2.
- **Timer event sub-process (`graph.rs`, `level2.rs`):** a top-level sub-process with `triggeredByEvent="true"` is simulated when it has
  exactly one start event with a timer definition; its start event's `SIM_Duration` is the timer wait from the run start.
  - A non-interrupting start event (`isInterrupting="false"`) spawns an event sub-process token at the trigger time while the main flow
    continues. Its internal flow runs to its internal end event, which finishes that token and counts it in `tokens_created` and
    `finished_tokens`. Its throughput time is measured from the trigger time.
  - An interrupting start event (the default when `isInterrupting` is absent) cancels the other active tokens of the run at the trigger
    time: active timed activities are recorded with the elapsed time up to the cancellation, their pending completion and boundary
    timers and pending parallel/inclusive joins are discarded, and the event sub-process token runs instead. The event sub-process's
    internal end event finishes that token.
  - A timer that fires after the main flow has already finished (no live tokens remain) does not fire and creates no token. Events
    from a cancelled generation are ignored.
  - Refused with plain messages: event sub-processes inside an embedded sub-process, event sub-processes without exactly one start
    event, event sub-processes whose start event is not a timer, sequence flows touching an event sub-process, and event sub-processes
    at Validation (Level 1 has no time to place the timer).
  - Event sub-processes and timer boundary events use the same interrupting-token bookkeeping (`live_tokens`, generation counter) so a
    cancelled activity no longer emits its outgoing flows or later completion.

## Tests

- `cargo test -p layoutcraft-sim` (63 tests): Level 1 standard loop count multiplies activity visits but not flows/end tokens,
  missing/zero/misplaced loop counts are refused, standard loop on an expanded sub-process is refused, timer event sub-process is
  refused at Validation; Level 2 standard loop sums three 5-minute iterations to a 15-minute makespan, a non-interrupting event
  sub-process at minute 3 runs beside a 10-minute main task (2 finished tokens, makespan 10, throughput sum 14), an interrupting event
  sub-process at minute 3 cancels the main task, records its 3-minute elapsed service, leaves its outgoing flow untaken and finishes at
  minute 7 (1 finished token), a late event sub-process timer after the main flow does not create a token, and a missing event
  sub-process timer duration is refused.
- `cargo test -p layoutcraft-engine --test simulation` (11 tests): an imported page with a standard-loop task reads `SIM_LoopCount` and
  `SIM_Duration` from Shape Data (three 4-minute iterations give a 12-minute makespan); an imported page with a top-level timer event
  sub-process reads its start event and internal task durations and gives the 7-minute interrupting makespan with the main flow's
  outgoing flow untaken.
- Existing engine, app and MCP simulation tests remain green.

## Limits and end of SIM-23

- SIM-23 is complete in three slices: inclusive gateway and intermediate-event delays ([92](92-simulation-inclusive-gateway.md)),
  event-based gateway and timer boundary events ([93](93-simulation-event-gateway-boundary.md)), and this event sub-process/standard-loop
  slice. Parallel event-based gateways, complex gateways, multi-instance markers, transaction and ad-hoc sub-processes, non-timer
  boundary events, timer boundaries on expanded sub-processes, event sub-processes inside embedded sub-processes and non-timer event
  sub-processes remain explicit refusals documented in [79](79-simulation.md).
- `SIM_LoopCount` is our product rule because the manual does not define how a standard-loop condition is evaluated; BPMN
  `loopCondition`/`loopMaximum` expressions are not evaluated.
- Event sub-process triggers are timer waits from the run start; message/error/signal/conditional event sub-process starts wait for
  event matching by a later slice (message/signal/link intermediate events are built in
  [95](95-simulation-message-signal-link.md)). Event sub-process throughput time starts at the trigger time, and cancelled tokens are not counted as
  finished or unfinished.
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
