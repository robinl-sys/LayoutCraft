//! Level 1, process validation: tokens from the start events travel through the process and the result counts what passed where (docs/79-simulation.md).
//!
//! Tokens are simulated one after another in a queue. Routing at an exclusive gateway is drawn from the seeded generator with the
//! `SIM_Probability` of each outgoing flow; an inclusive gateway selects one or more ways out by activation probability and its join waits for
//! the selected branches of the same activation group; a parallel gateway sends a token on every way out and waits for one token on each way in
//! before it fires. There is no time, no resource and no cost at this level. A run that reaches its step or token limit stops with a plain error
//! instead of hanging.
use std::collections::{HashMap, HashSet, VecDeque};

use layoutcraft_bpmn::model::{MessageFlow, Process};

use crate::graph::{EventBehavior, FlowKind, NodeKind, ProcessGraph};
use crate::rng::Rng;
use crate::{Error, Note, Parameters, SimulationProgress};

/// The default maximum number of nodes one token may visit before the run stops.
pub const DEFAULT_MAX_STEPS: u64 = 10_000;
/// The default maximum number of tokens a run may create (trigger tokens plus tokens forked by splits).
pub const DEFAULT_MAX_TOKENS: u64 = 1_000_000;
/// The default seed. A run with the same input and the same seed gives the same result.
pub const DEFAULT_SEED: u64 = 1;

/// Options of a Level 1 run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level1Options {
    /// Seed of the random generator that chooses the ways out of exclusive gateways.
    pub seed: u64,
    /// How many nodes one token may visit; reaching it stops the run with an error.
    pub max_steps: u64,
    /// How many tokens the run may create in all; reaching it stops the run with an error.
    pub max_tokens: u64,
}

impl Default for Level1Options {
    fn default() -> Self {
        Self { seed: DEFAULT_SEED, max_steps: DEFAULT_MAX_STEPS, max_tokens: DEFAULT_MAX_TOKENS }
    }
}

/// Tokens that crossed one sequence flow. A flow is activated when `tokens` is greater than zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowResult {
    pub id: String,
    pub name: Option<String>,
    /// Ids of the source and target nodes.
    pub source: String,
    pub target: String,
    pub tokens: u64,
}

/// Tokens that entered one activity (task, sub-process, call activity or intermediate event). `kind` is the BPMN element name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityResult {
    pub id: String,
    pub name: Option<String>,
    pub kind: &'static str,
    pub tokens: u64,
}

/// Tokens that reached one end event (including the end events of embedded sub-processes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndEventResult {
    pub id: String,
    pub name: Option<String>,
    pub tokens: u64,
}

/// Tokens that did not finish, and where they stopped. `reason` is `"no outgoing flow"`, `"waiting at a parallel join"` or
/// `"waiting at an inclusive join"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stuck {
    pub element: String,
    pub name: Option<String>,
    pub tokens: u64,
    pub reason: &'static str,
}

/// The result of a Level 1 run (process validation).
#[derive(Clone, Debug, PartialEq)]
pub struct Level1Results {
    pub seed: u64,
    /// Tokens generated at the top-level start events (the sum of their trigger counts).
    pub trigger_tokens: u64,
    /// Tokens created in all: the trigger tokens plus the tokens forked by splits and sub-process entries.
    pub tokens_created: u64,
    /// Tokens that reached a top-level end event.
    pub finished_tokens: u64,
    /// Tokens that stopped at a dead end or wait at a parallel join.
    pub unfinished_tokens: u64,
    /// Whether every token generated or forked finished (`unfinished_tokens == 0`).
    pub all_finished: bool,
    /// One entry per sequence flow, in graph order.
    pub flows: Vec<FlowResult>,
    /// One entry per task, sub-process, call activity and intermediate event, in graph order.
    pub activities: Vec<ActivityResult>,
    /// One entry per end event, in graph order.
    pub end_events: Vec<EndEventResult>,
    /// Only the elements where tokens did not finish.
    pub stuck: Vec<Stuck>,
    /// Things the graph or the run did that the person should know; not errors.
    pub notes: Vec<Note>,
}

/// Runs Level 1 (process validation) on one `process` with `parameters` and `options`.
pub fn simulate_level1(process: &Process, parameters: &Parameters, options: &Level1Options) -> Result<Level1Results, Error> {
    simulate_level1_processes(&[process], &[], parameters, options)
}

/// Runs Level 1 (process validation) on one or more `processes` connected by `message_flows`.
pub fn simulate_level1_processes(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level1Options,
) -> Result<Level1Results, Error> {
    let mut always = |_: SimulationProgress| true;
    simulate_level1_processes_with_control(processes, message_flows, parameters, options, &mut always)
}

/// Runs Level 1 like `simulate_level1_processes`, calling `control` with progress after each token created or processed; when
/// `control` returns false the run stops with `Error::Cancelled` and no results.
pub fn simulate_level1_processes_with_control(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level1Options,
    control: &mut dyn FnMut(SimulationProgress) -> bool,
) -> Result<Level1Results, Error> {
    let graph = ProcessGraph::from_processes(processes, message_flows)?;
    if let Some(node) = graph.nodes.iter().find(|node| matches!(node.kind, NodeKind::Boundary { .. })) {
        return Err(Error::Unsupported {
            element: node.id.clone(),
            message: "Timer boundary events are simulated in Time analysis (Level 2) only; Validation cannot place the timer.".to_string(),
        });
    }
    if let Some(node) = graph.nodes.iter().find(|node| matches!(node.kind, NodeKind::EventSubProcess { .. })) {
        return Err(Error::Unsupported {
            element: node.id.clone(),
            message: "Event sub-processes are simulated in Time analysis (Level 2) only; Validation has no time to trigger the timer.".to_string(),
        });
    }
    let weights = validate_and_compute_weights(&graph, parameters, true)?;
    validate_trigger_counts(&graph, parameters)?;
    validate_loop_counts(&graph, parameters)?;
    let loop_counts = loop_counts_for(&graph, parameters);
    Runner::new(&graph, &weights, loop_counts, *options, control).run(parameters)
}

pub(crate) fn validate_loop_counts(graph: &ProcessGraph, parameters: &Parameters) -> Result<(), Error> {
    for (id, &count) in &parameters.loop_counts {
        let Some(node) = graph.nodes.iter().find(|node| &node.id == id) else {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "A loop count was given for an element that is not in the process.".to_string(),
            });
        };
        if !matches!(node.kind, NodeKind::Activity { standard_loop: true, .. }) {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "A loop count is only used on an activity with a standard loop marker.".to_string(),
            });
        }
        if count == 0 {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A loop count must be at least 1.".to_string() });
        }
    }
    for node in &graph.nodes {
        if matches!(node.kind, NodeKind::Activity { standard_loop: true, .. }) && !parameters.loop_counts.contains_key(&node.id) {
            return Err(Error::InvalidParameter {
                element: node.id.clone(),
                message: "The standard loop activity has no loop count; set SIM_LoopCount.".to_string(),
            });
        }
    }
    Ok(())
}

pub(crate) fn loop_counts_for(graph: &ProcessGraph, parameters: &Parameters) -> Vec<u64> {
    graph
        .nodes
        .iter()
        .map(|node| {
            if matches!(node.kind, NodeKind::Activity { standard_loop: true, .. }) {
                parameters.loop_counts.get(&node.id).copied().unwrap_or(1)
            } else {
                1
            }
        })
        .collect()
}

pub(crate) fn validate_trigger_counts(graph: &ProcessGraph, parameters: &Parameters) -> Result<(), Error> {
    let start_ids: HashSet<&str> = graph.starts.iter().map(|&index| graph.nodes[index].id.as_str()).collect();
    for (id, &count) in &parameters.trigger_counts {
        if !start_ids.contains(id.as_str()) {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "A trigger count was given for an element that is not a top-level start event.".to_string(),
            });
        }
        if count == 0 {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A trigger count must be at least 1.".to_string() });
        }
    }
    for &index in &graph.starts {
        let id = &graph.nodes[index].id;
        if !parameters.trigger_counts.contains_key(id) {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "The start event has no trigger count; set how many tokens it generates.".to_string(),
            });
        }
    }
    Ok(())
}

/// Checks the probabilities and computes, for every exclusive or inclusive gateway, the percentage chance or activation probability of each
/// outgoing flow (flow index, percent).
pub(crate) type GatewayWeights = Vec<Option<Vec<(usize, f64)>>>;

pub(crate) fn validate_and_compute_weights(graph: &ProcessGraph, parameters: &Parameters, event_based_probabilities: bool) -> Result<GatewayWeights, Error> {
    for (flow_id, &percent) in &parameters.probabilities {
        if !percent.is_finite() || !(0.0..=100.0).contains(&percent) {
            return Err(Error::InvalidParameter {
                element: flow_id.clone(),
                message: "A probability must be a finite number from 0 to 100.".to_string(),
            });
        }
        let flow_index = graph.flows.iter().position(|flow| &flow.id == flow_id).ok_or_else(|| Error::InvalidParameter {
            element: flow_id.clone(),
            message: "A probability was given for a sequence flow that is not in the process.".to_string(),
        })?;
        let source = graph.flows[flow_index].source;
        let exclusive_or_inclusive = matches!(graph.nodes[source].kind, NodeKind::ExclusiveGateway { .. } | NodeKind::InclusiveGateway { .. });
        let event_based = matches!(graph.nodes[source].kind, NodeKind::EventBasedGateway);
        if !exclusive_or_inclusive && !(event_based && event_based_probabilities) {
            let message = if event_based {
                "A probability on a sequence flow out of an event-based gateway is only used in Validation (Level 1); Time analysis chooses the catching event by its SIM_Duration waiting time.".to_string()
            } else {
                "A probability is only used on a sequence flow out of an exclusive, inclusive or event-based gateway.".to_string()
            };
            return Err(Error::InvalidParameter { element: flow_id.clone(), message });
        }
    }

    let mut weights: GatewayWeights = vec![None; graph.nodes.len()];
    for (index, node) in graph.nodes.iter().enumerate() {
        match node.kind {
            NodeKind::ExclusiveGateway { default_flow } => weights[index] = Some(exclusive_weights(node, graph, parameters, default_flow)?),
            NodeKind::InclusiveGateway { default_flow } => weights[index] = Some(inclusive_weights(node, graph, parameters, default_flow)?),
            NodeKind::EventBasedGateway if event_based_probabilities => weights[index] = Some(exclusive_weights(node, graph, parameters, None)?),
            _ => {}
        }
    }
    Ok(weights)
}

fn exclusive_weights(node: &crate::graph::Node, graph: &ProcessGraph, parameters: &Parameters, default_flow: Option<usize>) -> Result<Vec<(usize, f64)>, Error> {
    if node.outgoing.is_empty() {
        return Ok(Vec::new());
    }
    let mut explicit_sum = 0.0;
    let mut entries: Vec<(usize, Option<f64>)> = Vec::with_capacity(node.outgoing.len());
    for &flow_index in &node.outgoing {
        let flow = &graph.flows[flow_index];
        let explicit = parameters.probabilities.get(&flow.id).copied();
        if explicit.is_some() && Some(flow_index) == default_flow {
            return Err(Error::InvalidParameter {
                element: flow.id.clone(),
                message: "The default flow takes the remaining probability and cannot also have a probability.".to_string(),
            });
        }
        if let Some(percent) = explicit {
            explicit_sum += percent;
        }
        entries.push((flow_index, explicit));
    }
    if explicit_sum > 100.0 + 1e-9 {
        return Err(Error::InvalidParameter {
            element: node.id.clone(),
            message: format!("The probabilities of the outgoing flows of the gateway \"{}\" add up to more than 100.", node.id),
        });
    }
    let missing = entries.iter().filter(|(_, value)| value.is_none()).count();
    if missing == 0 && (explicit_sum - 100.0).abs() > 1e-6 {
        return Err(Error::InvalidParameter {
            element: node.id.clone(),
            message: format!(
                "The probabilities of the outgoing flows of the gateway \"{}\" add up to {}, not 100; leave a flow without a probability to take the rest.",
                node.id, explicit_sum
            ),
        });
    }
    // Explicit values are used as given; whatever remains is divided equally among the outgoing flows without a value (the default flow is
    // one of them when it has no value). With no explicit values at all every flow gets the same share.
    let share = if missing > 0 { (100.0 - explicit_sum).max(0.0) / missing as f64 } else { 0.0 };
    let computed: Vec<(usize, f64)> = entries.into_iter().map(|(flow_index, value)| (flow_index, value.unwrap_or(share))).collect();
    let total: f64 = computed.iter().map(|(_, weight)| *weight).sum();
    if total <= 0.0 {
        return Err(Error::InvalidParameter {
            element: node.id.clone(),
            message: format!("No outgoing flow of the gateway \"{}\" has a positive probability.", node.id),
        });
    }
    Ok(computed)
}

/// Activation probabilities of an inclusive gateway: each outgoing flow is selected independently with its percent unless a flow is left to take
/// the remaining share; the default flow takes the remaining share and is the fallback when no flow is selected.
fn inclusive_weights(node: &crate::graph::Node, graph: &ProcessGraph, parameters: &Parameters, default_flow: Option<usize>) -> Result<Vec<(usize, f64)>, Error> {
    if node.outgoing.is_empty() {
        return Ok(Vec::new());
    }
    let mut explicit_sum = 0.0;
    let mut entries: Vec<(usize, Option<f64>)> = Vec::with_capacity(node.outgoing.len());
    for &flow_index in &node.outgoing {
        let flow = &graph.flows[flow_index];
        let explicit = parameters.probabilities.get(&flow.id).copied();
        if explicit.is_some() && Some(flow_index) == default_flow {
            return Err(Error::InvalidParameter {
                element: flow.id.clone(),
                message: "The default flow takes the remaining activation probability and cannot also have a probability.".to_string(),
            });
        }
        if let Some(percent) = explicit {
            explicit_sum += percent;
        }
        entries.push((flow_index, explicit));
    }
    let missing = entries.iter().filter(|(_, value)| value.is_none()).count();
    let share = if missing > 0 { (100.0 - explicit_sum).max(0.0) / missing as f64 } else { 0.0 };
    let computed: Vec<(usize, f64)> = entries.into_iter().map(|(flow_index, value)| (flow_index, value.unwrap_or(share))).collect();
    let total: f64 = computed.iter().map(|(_, weight)| *weight).sum();
    if total <= 0.0 {
        return Err(Error::InvalidParameter {
            element: node.id.clone(),
            message: format!("No outgoing flow of the gateway \"{}\" has a positive activation probability.", node.id),
        });
    }
    Ok(computed)
}

/// The activation group an inclusive split started: `group` is unique per split firing and `selected` are the outgoing flow indices it chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Activation {
    pub(crate) group: u64,
    pub(crate) selected: Vec<usize>,
}

#[derive(Clone, Debug)]
struct Token {
    at: usize,
    via: Option<usize>,
    steps: u64,
    activation: Option<Activation>,
}

pub(crate) fn pick_flow(weights: &[(usize, f64)], rng: &mut Rng) -> usize {
    let total: f64 = weights.iter().map(|(_, weight)| *weight).sum();
    let draw = rng.next_f64() * total;
    let mut running = 0.0;
    for &(flow_index, weight) in weights {
        if weight <= 0.0 {
            continue;
        }
        running += weight;
        if draw < running {
            return flow_index;
        }
    }
    weights.iter().rev().find(|(_, weight)| *weight > 0.0).map(|(flow_index, _)| *flow_index).unwrap_or(weights[0].0)
}

/// Selects the outgoing flows of an inclusive split: each flow with a positive activation probability is drawn independently; a flow at 100 is
/// always selected and at 0 never. When no flow is selected, the default flow is taken when there is one, otherwise one flow is drawn by weight.
pub(crate) fn pick_inclusive_flows(weights: &[(usize, f64)], default_flow: Option<usize>, rng: &mut Rng) -> Vec<usize> {
    let mut selected = Vec::new();
    for &(flow_index, weight) in weights {
        if weight <= 0.0 {
            continue;
        }
        if weight >= 100.0 - 1e-9 || rng.next_f64() * 100.0 < weight {
            selected.push(flow_index);
        }
    }
    if selected.is_empty() {
        if let Some(default) = default_flow.filter(|flow| weights.iter().any(|(index, _)| index == flow)) {
            selected.push(default);
        } else if !weights.is_empty() {
            selected.push(pick_flow(weights, rng));
        }
    }
    selected
}

/// How many tokens of `activation` are expected at an inclusive join: the selected flows that can reach the join in the graph (at least one).
pub(crate) fn expected_arrivals(graph: &ProcessGraph, activation: &Activation, join: usize) -> usize {
    activation
        .selected
        .iter()
        .filter(|&&flow_index| reaches(graph, graph.flows[flow_index].target, join))
        .count()
        .max(1)
}

fn reaches(graph: &ProcessGraph, from: usize, to: usize) -> bool {
    if from == to {
        return true;
    }
    let mut stack = vec![from];
    let mut seen = HashSet::new();
    while let Some(at) = stack.pop() {
        if !seen.insert(at) {
            continue;
        }
        for &flow_index in &graph.nodes[at].outgoing {
            let target = graph.flows[flow_index].target;
            if target == to {
                return true;
            }
            stack.push(target);
        }
    }
    false
}

struct Runner<'a, 'c> {
    graph: &'a ProcessGraph,
    weights: &'a [Option<Vec<(usize, f64)>>],
    control: &'c mut dyn FnMut(SimulationProgress) -> bool,
    events: u64,
    loop_counts: Vec<u64>,
    options: Level1Options,
    rng: Rng,
    queue: VecDeque<Token>,
    flow_counts: Vec<u64>,
    visits: Vec<u64>,
    stuck: Vec<u64>,
    stuck_reason: Vec<Option<&'static str>>,
    pending: Vec<Vec<u64>>,
    /// Tokens waiting at an inclusive join, by activation group.
    inclusive_pending: Vec<HashMap<u64, Vec<Token>>>,
    next_group: u64,
    /// Messages delivered before a message catch event had a waiting token, and tokens waiting at message catch events.
    message_pending: Vec<u64>,
    message_waiting: Vec<Vec<Token>>,
    /// Tokens waiting at signal catch events by signal key.
    signal_waiting: HashMap<String, Vec<(usize, Token)>>,
    created: u64,
    finished: u64,
}

impl<'a, 'c> Runner<'a, 'c> {
    fn new(
        graph: &'a ProcessGraph,
        weights: &'a [Option<Vec<(usize, f64)>>],
        loop_counts: Vec<u64>,
        options: Level1Options,
        control: &'c mut dyn FnMut(SimulationProgress) -> bool,
    ) -> Self {
        let pending =
            graph
                .nodes
                .iter()
                .map(|node| {
                    if matches!(node.kind, NodeKind::ParallelGateway) && node.incoming.len() > 1 {
                        vec![0u64; node.incoming.len()]
                    } else {
                        Vec::new()
                    }
                })
                .collect();
        Self {
            graph,
            weights,
            control,
            events: 0,
            loop_counts,
            options,
            rng: Rng::seeded(options.seed),
            queue: VecDeque::new(),
            flow_counts: vec![0; graph.flows.len()],
            visits: vec![0; graph.nodes.len()],
            stuck: vec![0; graph.nodes.len()],
            stuck_reason: vec![None; graph.nodes.len()],
            pending,
            inclusive_pending: (0..graph.nodes.len()).map(|_| HashMap::new()).collect(),
            next_group: 0,
            message_pending: vec![0; graph.nodes.len()],
            message_waiting: (0..graph.nodes.len()).map(|_| Vec::new()).collect(),
            signal_waiting: HashMap::new(),
            created: 0,
            finished: 0,
        }
    }

    fn report(&mut self) -> Result<(), Error> {
        self.events += 1;
        let progress = SimulationProgress { simulated_time: 0.0, tokens_created: self.created, tokens_finished: self.finished, events_processed: self.events };
        if !(self.control)(progress) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }

    fn mark_stuck(&mut self, index: usize, reason: &'static str) {
        self.stuck[index] += 1;
        if self.stuck_reason[index].is_none() {
            self.stuck_reason[index] = Some(reason);
        }
    }

    fn check_token_limit(&self, element: &str) -> Result<(), Error> {
        if self.created > self.options.max_tokens {
            return Err(Error::LimitReached { element: element.to_string(), limit: self.options.max_tokens, what: "tokens in all" });
        }
        Ok(())
    }

    /// Sends `token` along one sequence flow: counts the flow and queues the token at its target.
    fn emit_flow(&mut self, flow_index: usize, mut token: Token) {
        self.flow_counts[flow_index] += 1;
        let target = self.graph.flows[flow_index].target;
        token.at = target;
        token.via = Some(flow_index);
        self.queue.push_back(token);
    }

    /// Sends `token` along the chosen outgoing flows of an inclusive split (the token is reused for the first flow; the others are forked).
    fn emit_selected(&mut self, source: usize, selected: &[usize], token: Token) -> Result<(), Error> {
        if selected.is_empty() {
            self.mark_stuck(source, "no outgoing flow");
            return Ok(());
        }
        let mut flows = selected.iter().copied();
        if let Some(first) = flows.next() {
            self.emit_flow(first, token.clone());
        }
        for flow_index in flows {
            self.created += 1;
            self.check_token_limit(&self.graph.nodes[source].id.clone())?;
            self.emit_flow(flow_index, token.clone());
        }
        Ok(())
    }

    /// Sends `token` along every outgoing flow of `source` (the token is reused for the first flow; the others are forked).
    fn emit_all(&mut self, source: usize, token: Token) -> Result<(), Error> {
        let outgoing = self.graph.nodes[source].outgoing.clone();
        if outgoing.is_empty() {
            self.mark_stuck(source, "no outgoing flow");
            return Ok(());
        }
        let mut flows = outgoing.into_iter();
        if let Some(first) = flows.next() {
            self.emit_flow(first, token.clone());
        }
        for flow_index in flows {
            self.created += 1;
            self.check_token_limit(&self.graph.nodes[source].id.clone())?;
            self.emit_flow(flow_index, token.clone());
        }
        Ok(())
    }

    /// Sends `token` to every entry start event of an embedded sub-process (the token is reused for the first entry; the others are forked).
    fn emit_entry(&mut self, source: usize, entry: &[usize], token: Token) -> Result<(), Error> {
        let mut targets = entry.iter();
        if let Some(&first) = targets.next() {
            self.queue.push_back(Token { at: first, via: None, steps: token.steps, activation: token.activation.clone() });
        }
        for &target in targets {
            self.created += 1;
            self.check_token_limit(&self.graph.nodes[source].id.clone())?;
            self.queue.push_back(Token { at: target, via: None, steps: token.steps, activation: token.activation.clone() });
        }
        Ok(())
    }

    fn inclusive_gateway(&mut self, index: usize, default_flow: Option<usize>, mut token: Token) -> Result<(), Error> {
        let incoming = self.graph.nodes[index].incoming.len();
        let outgoing = self.graph.nodes[index].outgoing.clone();
        if incoming > 1 {
            if let Some(activation) = token.activation.clone() {
                let expected = expected_arrivals(self.graph, &activation, index);
                if expected > 1 {
                    let group = activation.group;
                    let entry = self.inclusive_pending[index].entry(group).or_default();
                    entry.push(token);
                    if entry.len() < expected {
                        return Ok(());
                    }
                    let waiting = self.inclusive_pending[index].remove(&group).unwrap_or_default();
                    let steps = waiting.iter().map(|item| item.steps).max().unwrap_or(0);
                    let mut released = waiting.into_iter().next().unwrap();
                    released.steps = steps;
                    released.activation = None;
                    token = released;
                } else {
                    token.activation = None;
                }
            }
        }
        if outgoing.is_empty() {
            self.mark_stuck(index, "no outgoing flow");
            return Ok(());
        }
        if token.activation.is_some() {
            if outgoing.len() > 1 {
                return Err(Error::Unsupported {
                    element: self.graph.nodes[index].id.clone(),
                    message: format!(
                        "The inclusive gateway \"{}\" splits inside another inclusive split; nested inclusive splits are not simulated yet.",
                        self.graph.nodes[index].id
                    ),
                });
            }
            self.emit_flow(outgoing[0], token);
            return Ok(());
        }
        let selected = {
            let weights = self.weights[index].as_deref().unwrap_or(&[]);
            if weights.is_empty() {
                Vec::new()
            } else {
                pick_inclusive_flows(weights, default_flow, &mut self.rng)
            }
        };
        if selected.is_empty() {
            self.mark_stuck(index, "no outgoing flow");
            return Ok(());
        }
        if selected.len() > 1 {
            self.next_group += 1;
            token.activation = Some(Activation { group: self.next_group, selected: selected.clone() });
        }
        self.emit_selected(index, &selected, token)
    }

    fn deliver_message(&mut self, target: usize) -> Result<(), Error> {
        if let Some(token) = self.message_waiting[target].pop() {
            self.emit_all(target, token)?;
        } else {
            self.message_pending[target] += 1;
        }
        Ok(())
    }

    fn message_throw(&mut self, index: usize, token: Token) -> Result<(), Error> {
        let outgoing: Vec<usize> = self
            .graph
            .flows
            .iter()
            .enumerate()
            .filter(|(_, flow)| flow.kind == FlowKind::Message && flow.source == index)
            .map(|(flow_index, _)| flow_index)
            .collect();
        if !outgoing.is_empty() {
            for flow_index in outgoing {
                self.flow_counts[flow_index] += 1;
                let target = self.graph.flows[flow_index].target;
                self.deliver_message(target)?;
            }
        } else if let NodeKind::Activity { event: EventBehavior::MessageThrow { key }, .. } = &self.graph.nodes[index].kind {
            let key = key.clone();
            let targets: Vec<usize> = self
                .graph
                .nodes
                .iter()
                .enumerate()
                .filter_map(|(target, node)| match &node.kind {
                    NodeKind::Activity { event: EventBehavior::MessageCatch { key: other }, .. } if other == &key => Some(target),
                    _ => None,
                })
                .collect();
            for target in targets {
                self.deliver_message(target)?;
            }
        }
        self.emit_all(index, token)
    }

    fn signal_throw(&mut self, index: usize, token: Token) -> Result<(), Error> {
        let key = match &self.graph.nodes[index].kind {
            NodeKind::Activity { event: EventBehavior::SignalThrow { key }, .. } => key.clone(),
            _ => String::new(),
        };
        let waiting = self.signal_waiting.remove(&key).unwrap_or_default();
        for (catch, waiting_token) in waiting {
            self.emit_all(catch, waiting_token)?;
        }
        self.emit_all(index, token)
    }

    fn link_throw(&mut self, index: usize, token: Token) -> Result<(), Error> {
        let target = match &self.graph.nodes[index].kind {
            NodeKind::Activity { event: EventBehavior::LinkThrow { target: Some(target), .. }, .. } => *target,
            _ => {
                return Err(Error::InvalidModel {
                    element: self.graph.nodes[index].id.clone(),
                    message: format!("The link throw event \"{}\" has no matching link catch event.", self.graph.nodes[index].id),
                });
            }
        };
        self.queue.push_back(Token { at: target, via: None, steps: token.steps, activation: token.activation });
        Ok(())
    }

    fn run(mut self, parameters: &Parameters) -> Result<Level1Results, Error> {
        for &start in &self.graph.starts {
            let id = &self.graph.nodes[start].id;
            let count = parameters.trigger_counts.get(id).copied().unwrap_or(0);
            for _ in 0..count {
                self.created += 1;
                self.check_token_limit(id)?;
                self.queue.push_back(Token { at: start, via: None, steps: 0, activation: None });
                self.report()?;
            }
        }
        let trigger_tokens = self.created;

        while let Some(mut token) = self.queue.pop_front() {
            self.report()?;
            token.steps += 1;
            if token.steps > self.options.max_steps {
                return Err(Error::LimitReached {
                    element: self.graph.nodes[token.at].id.clone(),
                    limit: self.options.max_steps,
                    what: "steps for one token",
                });
            }
            let index = token.at;
            let kind = self.graph.nodes[index].kind.clone();
            match kind {
                NodeKind::Start { .. } => self.emit_all(index, token)?,
                NodeKind::Activity { entry, standard_loop, event, .. } => {
                    let loops = if standard_loop { self.loop_counts[index] } else { 1 };
                    self.visits[index] += loops;
                    if loops > 1 {
                        token.steps = token.steps.saturating_add(loops - 1);
                        if token.steps > self.options.max_steps {
                            return Err(Error::LimitReached {
                                element: self.graph.nodes[index].id.clone(),
                                limit: self.options.max_steps,
                                what: "steps for one token",
                            });
                        }
                    }
                    if !entry.is_empty() {
                        self.emit_entry(index, &entry, token)?;
                    } else {
                        match event {
                            EventBehavior::MessageCatch { .. } => {
                                if self.message_pending[index] > 0 {
                                    self.message_pending[index] -= 1;
                                    self.emit_all(index, token)?;
                                } else {
                                    self.message_waiting[index].push(token);
                                }
                            }
                            EventBehavior::SignalCatch { key } => {
                                self.signal_waiting.entry(key).or_default().push((index, token));
                            }
                            EventBehavior::MessageThrow { .. } => self.message_throw(index, token)?,
                            EventBehavior::SignalThrow { .. } => self.signal_throw(index, token)?,
                            EventBehavior::LinkThrow { .. } => self.link_throw(index, token)?,
                            EventBehavior::LinkCatch { .. } | EventBehavior::None => self.emit_all(index, token)?,
                        }
                    }
                }
                NodeKind::EventSubProcess { .. } => {
                    return Err(Error::Unsupported {
                        element: self.graph.nodes[index].id.clone(),
                        message: "Event sub-processes are simulated in Time analysis (Level 2) only; Validation has no time to trigger the timer.".to_string(),
                    });
                }
                NodeKind::ExclusiveGateway { .. } => {
                    let chosen = {
                        let weights = self.weights[index].as_deref().unwrap_or(&[]);
                        if weights.is_empty() {
                            None
                        } else {
                            Some(pick_flow(weights, &mut self.rng))
                        }
                    };
                    match chosen {
                        Some(flow_index) => self.emit_flow(flow_index, token),
                        None => self.mark_stuck(index, "no outgoing flow"),
                    }
                }
                NodeKind::InclusiveGateway { default_flow } => self.inclusive_gateway(index, default_flow, token)?,
                NodeKind::EventBasedGateway => {
                    let chosen = {
                        let weights = self.weights[index].as_deref().unwrap_or(&[]);
                        if weights.is_empty() {
                            None
                        } else {
                            Some(pick_flow(weights, &mut self.rng))
                        }
                    };
                    match chosen {
                        Some(flow_index) => self.emit_flow(flow_index, token),
                        None => self.mark_stuck(index, "no outgoing flow"),
                    }
                }
                NodeKind::Boundary { .. } => {
                    return Err(Error::Unsupported {
                        element: self.graph.nodes[index].id.clone(),
                        message: "Timer boundary events are simulated in Time analysis (Level 2) only; Validation cannot place the timer.".to_string(),
                    });
                }
                NodeKind::ParallelGateway => {
                    let incoming = self.graph.nodes[index].incoming.clone();
                    if incoming.len() <= 1 {
                        self.emit_all(index, token)?;
                    } else {
                        let Some(position) = incoming.iter().position(|&flow| Some(flow) == token.via) else {
                            return Err(Error::InvalidModel {
                                element: self.graph.nodes[index].id.clone(),
                                message: format!(
                                    "A token reached the parallel gateway \"{}\" not by one of its incoming sequence flows.",
                                    self.graph.nodes[index].id
                                ),
                            });
                        };
                        self.pending[index][position] += 1;
                        if self.pending[index].iter().all(|&count| count > 0) {
                            for count in &mut self.pending[index] {
                                *count -= 1;
                            }
                            self.emit_all(index, token)?;
                        }
                    }
                }
                NodeKind::End { owner } => {
                    self.visits[index] += 1;
                    match owner {
                        Some(owner_index) => self.emit_all(owner_index, token)?,
                        None => self.finished += 1,
                    }
                }
            }
        }

        for (index, pending) in self.pending.iter().enumerate() {
            let waiting: u64 = pending.iter().sum();
            if waiting > 0 {
                self.stuck[index] += waiting;
                if self.stuck_reason[index].is_none() {
                    self.stuck_reason[index] = Some("waiting at a parallel join");
                }
            }
        }
        for (index, pending) in self.inclusive_pending.iter().enumerate() {
            let waiting: u64 = pending.values().map(|tokens| tokens.len() as u64).sum();
            if waiting > 0 {
                self.stuck[index] += waiting;
                if self.stuck_reason[index].is_none() {
                    self.stuck_reason[index] = Some("waiting at an inclusive join");
                }
            }
        }
        for (index, waiting) in self.message_waiting.iter().enumerate() {
            if !waiting.is_empty() {
                self.stuck[index] += waiting.len() as u64;
                if self.stuck_reason[index].is_none() {
                    self.stuck_reason[index] = Some("waiting for a message");
                }
            }
        }
        let signal_counts: Vec<(usize, u64)> = {
            let mut counts: HashMap<usize, u64> = HashMap::new();
            for list in self.signal_waiting.values() {
                for (index, _) in list {
                    *counts.entry(*index).or_default() += 1;
                }
            }
            counts.into_iter().collect()
        };
        for (index, count) in signal_counts {
            self.stuck[index] += count;
            if self.stuck_reason[index].is_none() {
                self.stuck_reason[index] = Some("waiting for a signal");
            }
        }

        let flows = self
            .graph
            .flows
            .iter()
            .enumerate()
            .map(|(index, flow)| FlowResult {
                id: flow.id.clone(),
                name: flow.name.clone(),
                source: self.graph.nodes[flow.source].id.clone(),
                target: self.graph.nodes[flow.target].id.clone(),
                tokens: self.flow_counts[index],
            })
            .collect();
        let activities = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| match &node.kind {
                NodeKind::Activity { kind, .. } => {
                    Some(ActivityResult { id: node.id.clone(), name: node.name.clone(), kind, tokens: self.visits[index] })
                }
                _ => None,
            })
            .collect();
        let end_events = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| match &node.kind {
                NodeKind::End { .. } => Some(EndEventResult { id: node.id.clone(), name: node.name.clone(), tokens: self.visits[index] }),
                _ => None,
            })
            .collect();
        let stuck: Vec<Stuck> = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| self.stuck[*index] > 0)
            .map(|(index, node)| Stuck {
                element: node.id.clone(),
                name: node.name.clone(),
                tokens: self.stuck[index],
                reason: self.stuck_reason[index].unwrap_or("no outgoing flow"),
            })
            .collect();
        let unfinished_tokens: u64 = self.stuck.iter().sum();

        Ok(Level1Results {
            seed: self.options.seed,
            trigger_tokens,
            tokens_created: self.created,
            finished_tokens: self.finished,
            unfinished_tokens,
            all_finished: unfinished_tokens == 0,
            flows,
            activities,
            end_events,
            stuck,
            notes: self.graph.notes.clone(),
        })
    }
}
