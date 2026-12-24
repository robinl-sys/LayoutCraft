//! Level 1, process validation: tokens from the start events travel through the process and the result counts what passed where (docs/79-simulation.md).
//!
//! Tokens are simulated one after another in a queue. Routing at an exclusive gateway is drawn from the seeded generator with the
//! `SIM_Probability` of each outgoing flow; a parallel gateway sends a token on every way out and waits for one token on each way in before it
//! fires. There is no time, no resource and no cost at this level. A run that reaches its step or token limit stops with a plain error instead
//! of hanging.
use std::collections::{HashSet, VecDeque};

use layoutcraft_bpmn::model::Process;

use crate::graph::{NodeKind, ProcessGraph};
use crate::rng::Rng;
use crate::{Error, Note, Parameters};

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

/// Tokens that did not finish, and where they stopped. `reason` is `"no outgoing flow"` or `"waiting at a parallel join"`.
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

/// Runs Level 1 (process validation) on `process` with `parameters` and `options`.
pub fn simulate_level1(process: &Process, parameters: &Parameters, options: &Level1Options) -> Result<Level1Results, Error> {
    let graph = ProcessGraph::from_process(process)?;
    let weights = validate_and_compute_weights(&graph, parameters)?;
    validate_trigger_counts(&graph, parameters)?;
    Runner::new(&graph, &weights, *options).run(parameters)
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

/// Checks the probabilities and computes, for every exclusive gateway, the percentage chance of each outgoing flow (flow index, percent).
pub(crate) type GatewayWeights = Vec<Option<Vec<(usize, f64)>>>;

pub(crate) fn validate_and_compute_weights(graph: &ProcessGraph, parameters: &Parameters) -> Result<GatewayWeights, Error> {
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
        if !matches!(graph.nodes[source].kind, NodeKind::ExclusiveGateway { .. }) {
            return Err(Error::InvalidParameter {
                element: flow_id.clone(),
                message: "A probability is only used on a sequence flow out of an exclusive gateway.".to_string(),
            });
        }
    }

    let mut weights: GatewayWeights = vec![None; graph.nodes.len()];
    for (index, node) in graph.nodes.iter().enumerate() {
        let NodeKind::ExclusiveGateway { default_flow } = node.kind else {
            continue;
        };
        if node.outgoing.is_empty() {
            weights[index] = Some(Vec::new());
            continue;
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
        // Explicit values are used as given; whatever remains is divided equally among the outgoing flows without a value (the default flow
        // is one of them when it has no value). With no explicit values at all every flow gets the same share.
        let share = if missing > 0 { (100.0 - explicit_sum).max(0.0) / missing as f64 } else { 0.0 };
        let computed: Vec<(usize, f64)> = entries.into_iter().map(|(flow_index, value)| (flow_index, value.unwrap_or(share))).collect();
        let total: f64 = computed.iter().map(|(_, weight)| *weight).sum();
        if total <= 0.0 {
            return Err(Error::InvalidParameter {
                element: node.id.clone(),
                message: format!("No outgoing flow of the gateway \"{}\" has a positive probability.", node.id),
            });
        }
        weights[index] = Some(computed);
    }
    Ok(weights)
}

#[derive(Clone, Copy, Debug)]
struct Token {
    at: usize,
    via: Option<usize>,
    steps: u64,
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

struct Runner<'a> {
    graph: &'a ProcessGraph,
    weights: &'a [Option<Vec<(usize, f64)>>],
    options: Level1Options,
    rng: Rng,
    queue: VecDeque<Token>,
    flow_counts: Vec<u64>,
    visits: Vec<u64>,
    stuck: Vec<u64>,
    stuck_reason: Vec<Option<&'static str>>,
    pending: Vec<Vec<u64>>,
    created: u64,
    finished: u64,
}

impl<'a> Runner<'a> {
    fn new(graph: &'a ProcessGraph, weights: &'a [Option<Vec<(usize, f64)>>], options: Level1Options) -> Self {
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
            options,
            rng: Rng::seeded(options.seed),
            queue: VecDeque::new(),
            flow_counts: vec![0; graph.flows.len()],
            visits: vec![0; graph.nodes.len()],
            stuck: vec![0; graph.nodes.len()],
            stuck_reason: vec![None; graph.nodes.len()],
            pending,
            created: 0,
            finished: 0,
        }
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

    /// Sends `token` along every outgoing flow of `source` (the token is reused for the first flow; the others are forked).
    fn emit_all(&mut self, source: usize, token: Token) -> Result<(), Error> {
        let outgoing = self.graph.nodes[source].outgoing.clone();
        if outgoing.is_empty() {
            self.mark_stuck(source, "no outgoing flow");
            return Ok(());
        }
        let mut flows = outgoing.into_iter();
        if let Some(first) = flows.next() {
            self.emit_flow(first, token);
        }
        for flow_index in flows {
            self.created += 1;
            self.check_token_limit(&self.graph.nodes[source].id.clone())?;
            self.emit_flow(flow_index, token);
        }
        Ok(())
    }

    /// Sends `token` to every entry start event of an embedded sub-process (the token is reused for the first entry; the others are forked).
    fn emit_entry(&mut self, source: usize, entry: &[usize], token: Token) -> Result<(), Error> {
        let mut targets = entry.iter();
        if let Some(&first) = targets.next() {
            self.queue.push_back(Token { at: first, via: None, steps: token.steps });
        }
        for &target in targets {
            self.created += 1;
            self.check_token_limit(&self.graph.nodes[source].id.clone())?;
            self.queue.push_back(Token { at: target, via: None, steps: token.steps });
        }
        Ok(())
    }

    fn run(mut self, parameters: &Parameters) -> Result<Level1Results, Error> {
        for &start in &self.graph.starts {
            let id = &self.graph.nodes[start].id;
            let count = parameters.trigger_counts.get(id).copied().unwrap_or(0);
            for _ in 0..count {
                self.created += 1;
                self.check_token_limit(id)?;
                self.queue.push_back(Token { at: start, via: None, steps: 0 });
            }
        }
        let trigger_tokens = self.created;

        while let Some(mut token) = self.queue.pop_front() {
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
                NodeKind::Start => self.emit_all(index, token)?,
                NodeKind::Activity { entry, .. } => {
                    self.visits[index] += 1;
                    if entry.is_empty() {
                        self.emit_all(index, token)?;
                    } else {
                        self.emit_entry(index, &entry, token)?;
                    }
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
