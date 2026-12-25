# 92. Simulation inclusive gateway and event delays (SIM-23 first slice)

Status: first slice of SIM-23 built 2026-12-25 in the simulation loop: inclusive gateway split and join with activation probabilities,
and optional `SIM_Duration` delays on intermediate catch and throw events at Level 2. Engine core in `rust/layoutcraft-sim`, read from
`SIM_*` Shape Data by `Engine::simulate_page`; no new MCP tool and no change to the MCP tool count (135). This is LayoutCraft's own
product definition of simulation, not BPMN execution semantics or a conformance claim; results remain estimates from a seeded sample.

## What is built

- **Graph (`layoutcraft-sim/src/graph.rs`):** `NodeKind::InclusiveGateway { default_flow }` is simulated instead of refused.
  Conditional sequence flows out of an inclusive gateway are accepted with the same "conditions are not evaluated" rule as exclusive
  gateways. Nested inclusive splits (an inclusive split reachable from another inclusive split before an inclusive join with several
  incoming flows) are refused on the graph with a plain `Unsupported` error naming the inner gateway. Standard loops get a specific
  refusal: the manual does not define how the loop condition is evaluated, so repetition is modelled with sequence flows; multi-instance,
  event sub-process, boundary events, ad-hoc and transaction sub-processes remain refused with their existing names.
- **Level 1 (`level1.rs`):** inclusive gateway activation probabilities and join synchronization (below).
- **Level 2 (`level2.rs`):** the same inclusive rules in the event queue, plus optional `SIM_Duration` on intermediate catch/throw events
  (a timer wait or event processing time, as the manual allows for events). Without a `SIM_Duration` row an intermediate event still takes
  no time. Tasks, call activities and empty sub-processes still require a duration; a duration on a sub-process container is still refused.
- **Engine glue (`layoutcraft-engine/src/simulation.rs`):** already reads `SIM_Probability` on connectors and `SIM_Duration` on shapes;
  the new shapes and connectors need no new row names or API changes. `SimulationRun::to_json` is unchanged; an unfinished token at an
  inclusive join appears in `stuck` with reason `waiting at an inclusive join`.

## Inclusive gateway rules

At an inclusive gateway `SIM_Probability` is an **activation probability** from 0 to 100 for each outgoing flow:

1. Values are independent per outgoing flow; several flows can carry 100 and all be activated, and their values need not add up to 100.
2. A flow marked as the gateway's default flow must not also carry a probability. Explicit values are used as given; the remaining share
   (`100 - sum explicit`, not below 0) is divided equally among outgoing flows without a value (including the default flow); with no explicit
   values every flow gets an equal share.
3. A split draws each positive flow independently (100 always, 0 never). If none is selected, it takes the default flow when there is one,
   otherwise one flow is chosen by weighted draw. If no outgoing flow has a positive activation probability the run is refused.
4. Every selected flow gets a token (the first reuses the token, the others are forked and count toward the token limit); the selected flows
   share one activation group id.
5. An inclusive gateway with several incoming flows waits for the selected branches of the same group that can reach it in the process graph
   (at least one). It does not wait for unselected branches. When those tokens have arrived, it consumes them into one token, consumes the
   group, and splits again if it has several outgoing flows. Tokens without a group pass through one at a time.
6. In Level 2 the join fires at the latest arrival time of the selected branches and keeps the earliest top-level start time for throughput
   time. Tokens still waiting at an inclusive join when the run ends are reported in `stuck` with reason `waiting at an inclusive join`.
7. Nested inclusive splits are refused when the graph is built, before any token moves.

## Tests

- `cargo test -p layoutcraft-sim` (52 tests): Level 1 inclusive split with both branches at 100 (hand-computed: 3 triggers, 6 tokens
  created, 3 finished, 3 on every branch and join flow), inclusive join with one unselected branch at 0 (hand-computed: 2 triggers, 2
  created, 2 finished, 0 on the unselected branch), independent equal-split activation relations, inclusive default flow and probability
  refusals, nested inclusive split refusal, and the updated unsupported list (event-based and complex gateways still refused). Level 2:
  inclusive join waits for the slower activated branch (10 minutes) and passes an unselected branch by; an intermediate timer event with
  `SIM_Duration` adds 2 minutes before a 6-minute call activity (makespan 8), and without the row still takes zero time.
- `cargo test -p layoutcraft-engine --test simulation` (9 tests): an imported BPMN page with an inclusive split and join and a timer
  intermediate event, with probabilities and durations set as Shape Data, gives 2 tokens on both inclusive branches at Level 1 and a 7
  minute makespan (5 minute slower branch + 2 minute timer wait) at Level 2.
- Existing engine, app and MCP simulation tests remain green.

## Limits and what remains of SIM-23

- Event-based gateway, boundary events (interrupting/non-interrupting and their triggers), event sub-process semantics and a standard-loop
  evaluation rule remain for the next SIM-23 slice. They are still refused explicitly with the element id; nothing is approximated
  silently.
- Inclusive join synchronization tracks one activation group per token and counts selected flows that can reach the join statically in
  the graph. Nested inclusive splits are refused; a selected branch that statically can reach the join but is routed away by an exclusive
  choice or ends elsewhere can leave a token waiting at the join, which is reported as stuck rather than guessed. A parallel split inside an
  inclusive branch can produce more tokens than selected flows; this is not treated as a BPMN execution semantics case.
- The probability/activation rules, join rule and event delay are product definitions, not BPMN 2.0 execution semantics; no comparison
  with Bizagi Modeler or another simulator was run by hand. Results are estimates from one seeded run.
- The engine's new refusal and stuck-reason texts are English; the German and Spanish engine message tables do not contain them yet.
