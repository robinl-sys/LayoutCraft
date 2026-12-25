# 95. Simulation message, signal and link event matching (SIM-24)

Status: SIM-24 built 2026-12-25 in the simulation loop: message events and message flows across pools, signal broadcast and link throw/catch
pairs by name, with missing pairs reported clearly. Engine core in `rust/layoutcraft-sim`, read from the page model by
`Engine::simulate_page`. No new Shape Data rows, no new MCP tool and no change to the MCP tool count (135). This is LayoutCraft's own
product definition of simulation, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Multiple processes (pools) together (`graph.rs`, `engine/simulation.rs`):** `ProcessGraph::from_processes`,
  `simulate_level1_processes` and `simulate_level2_processes` simulate all processes with content on the page together, connected by the
  page's collaboration message flows. `Engine::simulate_page` passes all page processes and message flows and adds a `process-chosen`
  note saying how many processes and message flows were simulated together. Each process with content still needs its own start and end
  event. Results `flows` include sequence flows and message flows (a message flow counts messages sent along it).
- **Message events (`EventBehavior::MessageThrow` / `MessageCatch`):** intermediate message throw and catch events match by message flow
  when a message flow leaves the throw event, else by key (message reference, then event name, then event id).
  - A message throw sends one message along each outgoing message flow (counting that flow and delivering to its target message catch
    event), or, with no outgoing message flow, to every message catch event with the same key. The throw token then continues along its
    outgoing sequence flows.
  - A message catch consumes one delivered message if one is pending and continues along its outgoing sequence flows; otherwise its token
    waits. A message sent before a catch token arrives is queued for that catch event, so either order works deterministically.
  - Tokens still waiting at a message catch when the run ends are reported in `stuck` with reason `waiting for a message`.
- **Signal events (`SignalThrow` / `SignalCatch`):** keyed by signal reference, then event name, then event id. A signal throw broadcasts
  to every signal catch token currently waiting with the same key (releasing them all along their catch event's outgoing flows) and then
  continues along its own outgoing sequence flows. A signal with no waiting catch is lost (BPMN signal broadcasts are not queued); a catch
  token waits until a signal arrives. Tokens still waiting are reported in `stuck` with reason `waiting for a signal`.
- **Link events (`LinkThrow` / `LinkCatch`):** keyed by link name (definition name, then event name, then event id). A link throw event
  jumps the token to the matching link catch event at the same simulated time (no sequence flow is traversed or counted). A link throw
  cannot have outgoing sequence flows and a link catch cannot have incoming sequence flows (refused); every link key needs exactly one link
  catch and at least one link throw.
- **Validation (`graph.rs`):** missing or ambiguous pairs stop the run with an `InvalidModel` finding naming the event:
  - a message throw with no outgoing message flow and no catching message event of the same name;
  - a message catch with no incoming message flow and no throwing message event of the same name;
  - a signal throw with no signal catch of that name, or a signal catch with no signal throw of that name;
  - a link throw with no (or more than one) link catch of that name, or a link catch with no link throw;
  - a message flow whose ends are not a message throw event and a message catch event (unsupported).
- **Durations:** message, signal and link intermediate events match/route immediately and take no `SIM_Duration`; a duration given on them
  is refused as an invalid parameter. Timer/plain intermediate events keep their optional `SIM_Duration` delay from [92](92-simulation-inclusive-gateway.md).
  A message/signal/link event-based gateway target chosen at wait 0 then waits for its message/signal (documented product rule; timed
  event-based gateways normally use timer catching events).

## Tests

- New `layoutcraft-sim/tests/events.rs` (5 tests): link throw jumps to same-named link catch (hand-computed 2 tokens end to end); missing
  signal throw, message catch and link catch/throw pairs each return an `InvalidModel` naming the event; signal broadcast releases both
  waiting catches beside the thrower (2 triggers + 1 parallel fork = 3 created and 3 finished); a two-pool message flow carries the token
  across pools at Level 1 (2 triggers, 2 finished, every sequence flow and the message flow 1 token, matching by name works without a
  message flow too); Level 2 message flow releases a waiting catch at minute 0 and gives a 5-minute makespan with `task_b` taking 5
  minutes.
- `cargo test -p layoutcraft-sim`: 68 tests (12 unit, 5 event matching, 33 Level 1, 18 Level 2) all pass.
- `cargo test -p layoutcraft-engine --test simulation`: 12 tests pass, including an imported two-pool collaboration with a message flow
  (Shape Data trigger counts, both processes simulated together, message flow 1 token) and a missing message pair reported as an
  `invalid-model` finding with the catch shape.
- Existing engine, app and MCP simulation tests remain green (event-based gateway test fixtures now use timer catching events for timed
  waits).

## Limits

- Message throw/catch matching supports intermediate message events and message flows between them; message start/end events keep their
  current source/sink treatment, send/receive tasks and message boundary events are not message-matched yet, and event sub-process starts
  match only timer waits (not message/signal starts yet).
- Signal broadcasts only reach catch tokens already waiting at the throw time; a broadcast with no waiting catch is lost (not queued).
  Signal/message events do not match cross-process data or correlation keys; tokens carry no data.
- Link keys must have one catch event per name; missing/duplicate pairs are refused.
- All page processes with content are simulated together now; a page with several unrelated processes needs a trigger count on every
  start event, where before only the first process was simulated.
- Not tried by hand in the app or compared with Bizagi Modeler; results are estimates from one seeded run.
