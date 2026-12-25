# 93. Simulation event-based gateway and timer boundary events (SIM-23 second slice)

Status: second slice of SIM-23 built 2026-12-25 in the simulation loop: exclusive event-based gateways with catching-event targets and
timer boundary events (interrupting and non-interrupting) on timed activities. Engine core in `rust/layoutcraft-sim`, read from
`SIM_*` Shape Data by `Engine::simulate_page`; no new MCP tool and no change to the MCP tool count (135). This is LayoutCraft's own
product definition of simulation, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Event-based gateway (`graph.rs`, `level1.rs`, `level2.rs`):** `NodeKind::EventBasedGateway`. The gateway must be followed by one or
  more intermediate catch events with an event definition (none events, tasks, other elements, a parallel event-based gateway and a
  gateway with no outgoing flow are refused with plain errors naming the gateway).
  - Level 1 (Validation): chooses one outgoing catching-event route by `SIM_Probability` with the exclusive-gateway remainder rules
    (equal split when unset; explicit probabilities must add up to 100 when all flows have one). The chosen catching event is entered
    and leaves along its outgoing flows; the other targets are not visited.
  - Level 2 (Time): chooses the catching event with the shortest sampled wait. Each target catching event's `SIM_Duration` is sampled
    independently (a target without `SIM_Duration` has wait 0); the smallest wait wins, ties go to the first outgoing target in model
    order. The chosen target is entered with that sampled wait as its service time (it is not sampled twice), so its service and the
    makespan include the wait; the other targets are not visited. `SIM_Probability` on event-based gateway flows is refused at
    Level 2 with a message pointing to Validation.
- **Timer boundary events (`graph.rs`, `level2.rs`):** `NodeKind::Boundary { host, interrupting }`. Only timer boundary events (a
  `timerEventDefinition`) are simulated; other boundary definitions are refused with a plain message. A boundary event must be attached
  to a timed activity: a task, a call activity or an empty embedded sub-process. A boundary event on an expanded sub-process with
  content, or on an element that is not an activity, is refused.
  - Level 1 refuses timer boundary events because Validation has no time to place the timer.
  - Level 2 requires a `SIM_Duration` on the boundary event (its timer wait). When a token enters the host activity, the host's service
    time and each attached timer are sampled; the host completion and every boundary timer are scheduled in the event queue.
  - An interrupting boundary event that fires before the host completes cancels the host completion, records the host activity with
    the elapsed time (arrival to interruption), and continues along the boundary event's outgoing flows. Later timers for that
    instance and the old completion are ignored.
  - A non-interrupting boundary event (`cancelActivity="false"`) fires along its outgoing flows while the host continues; it counts as
    a new token (`tokens_created` and the token limit). The host records its full service time when it completes.
  - If the host completes before a timer fires, or at the same simulated time (completion events are queued first), the timer does not
    fire. If the host has no outgoing flow at completion, the dead end is reported as unfinished as usual.
  - Boundary events are not listed in the `activities` table; their effect appears in the flows, end events and the host activity's
    time statistics. Tokens on the boundary path keep the host token's top-level start time for throughput time.

## Rules summary

| Construct | Level 1 (Validation) | Level 2 (Time) |
| --- | --- | --- |
| Event-based gateway (exclusive) | One target by `SIM_Probability` / equal shares; target must be a catching event with a definition | Target with shortest sampled catching-event wait (missing wait = 0, tie = model order); chosen event takes the wait as its service time; probabilities refused |
| Parallel event-based gateway | Refused | Refused |
| Timer boundary event on task/call activity/empty sub-process | Refused (needs time) | Fires at host start + sampled `SIM_Duration`; interrupting cancels host, non-interrupting spawns a token |
| Other boundary event definitions | Refused | Refused |
| Boundary event on expanded sub-process or non-activity | Refused | Refused |
| Event sub-process, standard loop | Refused (still remaining) | Refused (still remaining) |

## Tests

- `cargo test -p layoutcraft-sim` (58 tests): Level 1 event-based gateway equal split and forced probability, invalid targets (task,
  none event), parallel event-based refusal and timer boundary refusal at Validation; Level 2 event-based gateway choosing the shorter
  wait (3 minutes over 10, then 2 over 9), tie order, missing wait 0, probability refusal; interrupting boundary timer cancelling a
  10-minute task at minute 2, non-interrupting boundary spawning a token while the task finishes at minute 10, a timer after host
  completion not firing, missing boundary duration refusal, and boundary on an expanded sub-process refusal.
- `cargo test -p layoutcraft-engine --test simulation` (10 tests): an imported page with an event-based gateway and a timer boundary
  event reads `SIM_Duration` from the catching events and the boundary shape via Shape Data and produces the hand-computed makespans
  (4-minute winning timer catch; 3-minute interrupting boundary).
- Existing engine, app and MCP simulation tests remain green.

## Limits and what remains of SIM-23

- Event sub-process (`triggeredByEvent`) semantics and a standard-loop evaluation rule remain for the next SIM-23 slice. Standard loops
  already get a specific refusal because the manual does not define the loop condition rule.
- Timer boundary events are simulated on timed activities only; message/error/escalation/signal/conditional/compensation boundary events
  wait for a later slice (message/signal/link intermediate event matching is built in [95](95-simulation-message-signal-link.md)), and
  boundary events on expanded sub-processes need cancellation of inner tokens and are refused.
- Parallel event-based gateways are refused; only exclusive event-based gateways are simulated.
- Event-based gateway ties and boundary-timer ties at the same simulated time have deterministic model-order / completion-first rules
  documented above; they are our product definition, not BPMN execution semantics.
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
