//! Level 2, time analysis: tokens arrive over time, activities take a sampled service time and the result reports throughput times
//! (docs/79-simulation.md).
//!
//! A discrete-event queue advances the simulated clock in minutes; no clock of the machine is read and no thread is used. Activities have
//! unlimited capacity at this level, so a token starts its service as soon as it arrives (waiting time at an activity is zero); waiting that
//! does occur is a token held at a parallel join. Resources and their queues come with Level 3.
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

use layoutcraft_bpmn::model::{MessageFlow, Process};

use crate::graph::{EventBehavior, FlowKind, NodeKind, ProcessGraph};
use crate::level1::{
    expected_arrivals, loop_counts_for, pick_flow, pick_inclusive_flows, validate_and_compute_weights, validate_loop_counts, validate_trigger_counts,
    Activation, EndEventResult, FlowResult, GatewayWeights, Stuck, DEFAULT_MAX_STEPS, DEFAULT_MAX_TOKENS, DEFAULT_SEED,
};
use crate::calendar::{
    advance_open_for_holdings, calendars_overlap_within, next_open_for_calendar, open_minutes_between_for_holdings,
};
use crate::rng::Rng;
use crate::{Calendar, Error, Note, Parameters, ResourceNeed, SimulationProgress, SimulationStart};

/// The default maximum simulated time, in minutes (about two years of continuous running).
pub const DEFAULT_MAX_TIME: f64 = 1_000_000.0;

/// Options of a Level 2 run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level2Options {
    /// Seed of the random generator that chooses routes and draws durations and arrival intervals.
    pub seed: u64,
    /// How many nodes one token may visit; reaching it stops the run with an error.
    pub max_steps: u64,
    /// How many tokens the run may create in all; reaching it stops the run with an error.
    pub max_tokens: u64,
    /// The latest simulated time, in minutes, an event may be scheduled at; going past it stops the run with an error.
    pub max_time: f64,
}

impl Default for Level2Options {
    fn default() -> Self {
        Self { seed: DEFAULT_SEED, max_steps: DEFAULT_MAX_STEPS, max_tokens: DEFAULT_MAX_TOKENS, max_time: DEFAULT_MAX_TIME }
    }
}

/// Minimum, maximum, mean, population standard deviation and sum of a set of values, and how many there were.
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub count: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    /// Population standard deviation over the values: `sqrt(sum((x - mean)^2) / count)`; zero for one value.
    pub std_dev: f64,
    pub sum: f64,
}

/// Time spent at one activity (task, sub-process, call activity or intermediate event).
#[derive(Clone, Debug, PartialEq)]
pub struct ActivityTimeResult {
    pub id: String,
    pub name: Option<String>,
    /// The BPMN element name: a task type, `subProcess`, `callActivity`, `intermediateCatchEvent` or `intermediateThrowEvent`.
    pub kind: &'static str,
    /// Tokens that entered the activity.
    pub tokens: u64,
    /// Time between arriving and starting service, in minutes. None when no token entered. At Level 2 an activity has unlimited capacity,
    /// so this is zero for every token; it becomes meaningful with resources in Level 3.
    pub wait: Option<Stats>,
    /// Service time sampled for each token, in minutes.
    pub service: Option<Stats>,
    /// Time between arriving at the activity and leaving it (wait plus service), in minutes.
    pub throughput: Option<Stats>,
}

/// The result of a Level 2 run (time analysis).
#[derive(Clone, Debug, PartialEq)]
pub struct Level2Results {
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
    /// Time from a token's arrival at its top-level start event to its reaching a top-level end event, in minutes, over finished tokens.
    /// None when no token finished.
    pub throughput: Option<Stats>,
    /// The simulated time, in minutes, at which the last token finished at a top-level end event. None when no token finished.
    pub makespan: Option<f64>,
    /// Total time tokens waited at activities, in minutes: the sum of every activity's `wait.sum`. Zero at Level 2; at Level 3 it is the
    /// total time tokens waited for resources.
    pub total_wait: f64,
    /// One entry per sequence flow, in graph order.
    pub flows: Vec<FlowResult>,
    /// One entry per task, sub-process, call activity and intermediate event, in graph order.
    pub activities: Vec<ActivityTimeResult>,
    /// One entry per end event, in graph order.
    pub end_events: Vec<EndEventResult>,
    /// Only the elements where tokens did not finish.
    pub stuck: Vec<Stuck>,
    /// Things the graph or the run did that the person should know; not errors.
    pub notes: Vec<Note>,
}

/// The result of one resource in a Level 3 run.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceResult {
    pub id: String,
    pub name: String,
    pub capacity: u64,
    /// Available capacity-minutes over the run: open minutes of the resource up to the horizon times its capacity. Without a calendar
    /// (or at Level 3, which assumes 24/7) this is `horizon * capacity`; with a calendar it counts only the open minutes.
    pub available_time: f64,
    /// Time units busy over the run, in minutes (sum over all capacity units, counted only while work was possible).
    pub busy_time: f64,
    /// Time units idle over the run, in minutes (`available_time - busy_time`, not below 0).
    pub idle_time: f64,
    /// Busy time as a percentage of available time (`busy_time / available_time * 100`; 0 when no time was available).
    pub utilization: f64,
    /// The resource's weekly calendar text at Level 4; None for an always-available (24/7) resource or at Level 3.
    pub calendar: Option<String>,
    /// How many times an activity acquired the resource.
    pub acquisitions: u64,
    /// 1-based bottleneck rank among resources that were acquired at least once: highest utilisation first, then highest waiting total,
    /// then highest busy time, then id ascending. None when the resource was never acquired.
    pub bottleneck_rank: Option<u64>,
    /// Ids of timed activities that acquired the resource, in first-acquisition order, without duplicates.
    pub activities: Vec<String>,
    /// Waiting time for the resource (arrival until acquisition), over acquisitions; None when never acquired.
    pub wait: Option<Stats>,
    /// Fixed cost charged for this resource: `capacity * fixed cost per unit`.
    pub fixed_cost: f64,
    /// Configured cost per busy hour and busy capacity unit.
    pub hourly_cost: f64,
    /// Time-based cost: `busy_time / 60 * hourly_cost`.
    pub unit_cost: f64,
    /// `fixed_cost + unit_cost`.
    pub total_cost: f64,
}

/// Level 3 cost totals: activity fixed cost, resource fixed cost, time-based resource cost and their sums.
#[derive(Clone, Debug, PartialEq)]
pub struct CostSummary {
    pub activity_fixed_cost: f64,
    pub resource_fixed_cost: f64,
    pub resource_unit_cost: f64,
    pub total_fixed_cost: f64,
    pub total_unit_cost: f64,
    pub total_cost: f64,
}

/// The result of a Level 3 run (resource analysis): the Level 2 time results, per-resource rows and cost totals.
#[derive(Clone, Debug, PartialEq)]
pub struct Level3Results {
    pub time: Level2Results,
    pub resources: Vec<ResourceResult>,
    pub costs: CostSummary,
}

/// Runs Level 2 (time analysis) on one `process` with `parameters` and `options`.
pub fn simulate_level2(process: &Process, parameters: &Parameters, options: &Level2Options) -> Result<Level2Results, Error> {
    simulate_level2_processes(&[process], &[], parameters, options)
}

/// Runs Level 2 (time analysis) on one or more `processes` connected by `message_flows`.
pub fn simulate_level2_processes(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
) -> Result<Level2Results, Error> {
    let mut always = |_: SimulationProgress| true;
    simulate_level2_processes_with_control(processes, message_flows, parameters, options, &mut always)
}

/// Runs Level 2 like `simulate_level2_processes`, calling `control` with progress after each scheduled event; when `control` returns
/// false the run stops with `Error::Cancelled` and no results.
pub fn simulate_level2_processes_with_control(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
    control: &mut dyn FnMut(SimulationProgress) -> bool,
) -> Result<Level2Results, Error> {
    let graph = ProcessGraph::from_processes(processes, message_flows)?;
    if !parameters.resources.is_empty() || !parameters.resource_assignments.is_empty() || !parameters.activity_fixed_costs.is_empty() {
        return Err(Error::InvalidParameter {
            element: String::new(),
            message: "Resources and costs are used by Resource analysis (Level 3) only; run level resources.".to_string(),
        });
    }
    let weights = validate_and_compute_weights(&graph, parameters, false)?;
    validate_trigger_counts(&graph, parameters)?;
    validate_loop_counts(&graph, parameters)?;
    validate_durations(&graph, parameters)?;
    validate_inter_arrivals(&graph, parameters)?;
    Runner::new(&graph, &weights, parameters, *options, false, control).run().map(|(results, _resources, _costs)| results)
}

/// Runs Level 3 (resource analysis) on one `process` with `parameters` and `options`.
pub fn simulate_level3(process: &Process, parameters: &Parameters, options: &Level2Options) -> Result<Level3Results, Error> {
    simulate_level3_processes(&[process], &[], parameters, options)
}

/// Runs Level 3 (resource analysis) on one or more `processes` connected by `message_flows`.
pub fn simulate_level3_processes(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
) -> Result<Level3Results, Error> {
    let mut always = |_: SimulationProgress| true;
    simulate_level3_processes_with_control(processes, message_flows, parameters, options, &mut always)
}

/// Runs Level 3 like `simulate_level3_processes`, with the optional progress/cancel control of `simulate_level2_processes_with_control`.
pub fn simulate_level3_processes_with_control(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
    control: &mut dyn FnMut(SimulationProgress) -> bool,
) -> Result<Level3Results, Error> {
    let graph = ProcessGraph::from_processes(processes, message_flows)?;
    let weights = validate_and_compute_weights(&graph, parameters, false)?;
    validate_trigger_counts(&graph, parameters)?;
    validate_loop_counts(&graph, parameters)?;
    validate_durations(&graph, parameters)?;
    validate_inter_arrivals(&graph, parameters)?;
    validate_resources(&graph, parameters, false)?;
    let (time, resources, costs) = Runner::new(&graph, &weights, parameters, *options, false, control).run()?;
    Ok(Level3Results { time, resources, costs })
}

/// Runs Level 4 (calendar analysis) on one `process` with `parameters` and `options`.
pub fn simulate_level4(process: &Process, parameters: &Parameters, options: &Level2Options) -> Result<Level3Results, Error> {
    simulate_level4_processes(&[process], &[], parameters, options)
}

/// Runs Level 4 (calendar analysis) on one or more `processes` connected by `message_flows`: Level 3 resource analysis with each
/// resource's weekly calendar applied (a resource without a calendar is available 24/7).
pub fn simulate_level4_processes(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
) -> Result<Level3Results, Error> {
    let mut always = |_: SimulationProgress| true;
    simulate_level4_processes_with_control(processes, message_flows, parameters, options, &mut always)
}

/// Runs Level 4 like `simulate_level4_processes`, with the optional progress/cancel control of `simulate_level2_processes_with_control`.
pub fn simulate_level4_processes_with_control(
    processes: &[&Process],
    message_flows: &[&MessageFlow],
    parameters: &Parameters,
    options: &Level2Options,
    control: &mut dyn FnMut(SimulationProgress) -> bool,
) -> Result<Level3Results, Error> {
    let graph = ProcessGraph::from_processes(processes, message_flows)?;
    let weights = validate_and_compute_weights(&graph, parameters, false)?;
    validate_trigger_counts(&graph, parameters)?;
    validate_loop_counts(&graph, parameters)?;
    validate_durations(&graph, parameters)?;
    validate_inter_arrivals(&graph, parameters)?;
    validate_resources(&graph, parameters, true)?;
    let (time, resources, costs) = Runner::new(&graph, &weights, parameters, *options, true, control).run()?;
    Ok(Level3Results { time, resources, costs })
}

fn validate_resources(graph: &ProcessGraph, parameters: &Parameters, use_calendars: bool) -> Result<(), Error> {
    for (id, resource) in &parameters.resources {
        if resource.capacity == 0 {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A resource capacity must be at least 1.".to_string() });
        }
        if resource.name.trim().is_empty() {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A resource needs a name.".to_string() });
        }
        if !resource.fixed_cost.is_finite() || resource.fixed_cost < 0.0 {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A resource fixed cost must be a finite number 0 or more.".to_string() });
        }
        if !resource.hourly_cost.is_finite() || resource.hourly_cost < 0.0 {
            return Err(Error::InvalidParameter { element: id.clone(), message: "A resource hourly cost must be a finite number 0 or more.".to_string() });
        }
    }
    for (activity_id, cost) in &parameters.activity_fixed_costs {
        let Some(node) = graph.nodes.iter().find(|node| &node.id == activity_id) else {
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: "An activity fixed cost was given for an element that is not in the process.".to_string(),
            });
        };
        let timed_activity = matches!(
            &node.kind,
            NodeKind::Activity { kind, entry, event: EventBehavior::None, .. } if entry.is_empty() && !is_intermediate_event(kind)
        );
        if !timed_activity {
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: "An activity fixed cost is only used on a timed activity (task, call activity or empty sub-process).".to_string(),
            });
        }
        if !cost.is_finite() || *cost < 0.0 {
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: "An activity fixed cost must be a finite number 0 or more.".to_string(),
            });
        }
    }
    for (activity_id, required) in &parameters.resource_assignments {
        if required.is_empty() {
            continue;
        }
        let Some(node) = graph.nodes.iter().find(|node| &node.id == activity_id) else {
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: "A resource requirement was given for an element that is not in the process.".to_string(),
            });
        };
        let timed_activity = matches!(
            &node.kind,
            NodeKind::Activity { kind, entry, event: EventBehavior::None, .. } if entry.is_empty() && !is_intermediate_event(kind)
        );
        if !timed_activity {
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: "A resource requirement is only used on a timed activity (task, call activity or empty sub-process).".to_string(),
            });
        }
        for group in required {
            if group.is_empty() {
                return Err(Error::InvalidParameter {
                    element: activity_id.clone(),
                    message: "Each resource requirement group needs at least one resource.".to_string(),
                });
            }
            for need in group {
                let Some(resource) = parameters.resources.get(&need.resource) else {
                    return Err(Error::InvalidParameter {
                        element: activity_id.clone(),
                        message: format!("The resource \"{}\" is not defined.", need.resource),
                    });
                };
                if need.quantity == 0 {
                    return Err(Error::InvalidParameter {
                        element: activity_id.clone(),
                        message: "A resource quantity must be at least 1.".to_string(),
                    });
                }
                if need.quantity > resource.capacity {
                    return Err(Error::InvalidParameter {
                        element: activity_id.clone(),
                        message: format!(
                            "The activity requires {} units of resource \"{}\", more than its capacity {}.",
                            need.quantity, need.resource, resource.capacity
                        ),
                    });
                }
            }
        }
        if !groups_fit(parameters, required, use_calendars) {
            let capacity_ok = groups_fit(parameters, required, false);
            return Err(Error::InvalidParameter {
                element: activity_id.clone(),
                message: if capacity_ok {
                    "The calendars of the required resources never overlap, so the activity could never work.".to_string()
                } else {
                    "The resource requirements cannot be met together within the resource capacities.".to_string()
                },
            });
        }
    }
    Ok(())
}

/// Whether some choice of one option per requirement group fits within every resource's capacity at the same time and, when
/// `use_calendars` is set, the chosen resources have at least one open minute in common in the week.
fn groups_fit(parameters: &Parameters, groups: &[Vec<ResourceNeed>], use_calendars: bool) -> bool {
    fn search(parameters: &Parameters, groups: &[Vec<ResourceNeed>], index: usize, chosen: &mut Vec<(String, u64)>, use_calendars: bool) -> bool {
        if index == groups.len() {
            if use_calendars {
                let mut calendars: Vec<&Calendar> = Vec::new();
                for (id, _) in chosen.iter() {
                    if let Some(calendar) = parameters.resources.get(id).and_then(|resource| resource.calendar.as_ref()) {
                        if !calendars.iter().any(|known| std::ptr::eq(*known, calendar)) {
                            calendars.push(calendar);
                        }
                    }
                }
                let start = parameters.simulation_start.unwrap_or_default();
                if !calendars_overlap_within(&calendars, start, 28 * 366) {
                    return false;
                }
            }
            return true;
        }
        for need in &groups[index] {
            let already: u64 = chosen.iter().filter(|(id, _)| *id == need.resource).map(|(_, quantity)| *quantity).sum();
            let capacity = parameters.resources.get(&need.resource).map(|resource| resource.capacity).unwrap_or(0);
            if already + need.quantity <= capacity {
                chosen.push((need.resource.clone(), need.quantity));
                if search(parameters, groups, index + 1, chosen, use_calendars) {
                    return true;
                }
                chosen.pop();
            }
        }
        false
    }
    search(parameters, groups, 0, &mut Vec::new(), use_calendars)
}

/// Whether a node takes a required time of its own: a task, a call activity, an empty embedded sub-process or a timer boundary event. An
/// embedded sub-process with content is timed by its internal activities.
fn needs_duration(kind: &NodeKind) -> bool {
    match kind {
        NodeKind::Activity { kind, entry, .. } => entry.is_empty() && !is_intermediate_event(kind),
        NodeKind::Boundary { .. } => true,
        NodeKind::Start { event_subprocess: true } => true,
        _ => false,
    }
}

/// Whether an activity node may take an optional delay of its own: an intermediate catch or throw event (a timer wait or event processing
/// time in the manual). An intermediate event without a duration takes no time.
fn allows_duration(kind: &NodeKind) -> bool {
    match kind {
        NodeKind::Activity { kind, entry, event: EventBehavior::None, .. } => entry.is_empty() && is_intermediate_event(kind),
        _ => false,
    }
}

fn is_intermediate_event(kind: &str) -> bool {
    matches!(kind, "intermediateCatchEvent" | "intermediateThrowEvent")
}

fn validate_durations(graph: &ProcessGraph, parameters: &Parameters) -> Result<(), Error> {
    for (id, duration) in &parameters.durations {
        let Some(node) = graph.nodes.iter().find(|node| &node.id == id) else {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "A duration was given for an element that is not an activity of the process.".to_string(),
            });
        };
        if !needs_duration(&node.kind) && !allows_duration(&node.kind) {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "A duration was given for an element that has no service time of its own; only tasks, call activities, empty sub-processes, intermediate events and timer boundary events take a duration.".to_string(),
            });
        }
        duration
            .validate()
            .map_err(|error| Error::InvalidParameter { element: id.clone(), message: format!("The duration is not valid: {error}") })?;
    }
    for node in &graph.nodes {
        if needs_duration(&node.kind) && !parameters.durations.contains_key(&node.id) {
            let message = match node.kind {
                NodeKind::Boundary { .. } => "The timer boundary event has no waiting time; set its duration.",
                NodeKind::Start { event_subprocess: true } => "The timer event sub-process start event has no waiting time; set its duration.",
                _ => "The activity has no service time; set its duration.",
            };
            return Err(Error::InvalidParameter { element: node.id.clone(), message: message.to_string() });
        }
    }
    Ok(())
}

fn validate_inter_arrivals(graph: &ProcessGraph, parameters: &Parameters) -> Result<(), Error> {
    for (id, interval) in &parameters.inter_arrivals {
        if !graph.starts.iter().any(|&start| &graph.nodes[start].id == id) {
            return Err(Error::InvalidParameter {
                element: id.clone(),
                message: "An inter-arrival was given for an element that is not a top-level start event.".to_string(),
            });
        }
        interval
            .validate()
            .map_err(|error| Error::InvalidParameter { element: id.clone(), message: format!("The inter-arrival is not valid: {error}") })?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Token {
    at: usize,
    via: Option<usize>,
    steps: u64,
    /// The simulated time at which this token arrived at its top-level start event; forked and joined tokens keep the earliest one.
    start_time: f64,
    activation: Option<Activation>,
    /// A waiting time sampled by an event-based gateway for the catching event this token is about to enter.
    preset_service: Option<f64>,
    /// Interrupting event sub-process generation this token belongs to; events from an older generation are ignored.
    generation: u64,
}

/// Why an event is in the queue.
#[derive(Clone, Copy, Debug)]
enum Purpose {
    /// A normal token arrival at `Token::at`.
    Normal,
    /// Completion of a timed host activity whose boundary timers were scheduled.
    ActivityFinish { instance: u64 },
    /// A timer boundary event firing for a host activity instance.
    BoundaryTimer { instance: u64, boundary: usize },
    /// A timer event sub-process triggering at its start event.
    EventSubProcessTrigger { subprocess: usize },
    /// A Level 4 wake-up at the next opening of a closed resource, to retry queued activities.
    CalendarWake,
}

#[derive(Clone, Debug)]
struct Event {
    time: f64,
    seq: u64,
    token: Token,
    purpose: Purpose,
}

/// A timed host activity that has timer boundary events scheduled or is holding resources.
#[derive(Clone, Debug)]
struct HostInstance {
    host: usize,
    start_time: f64,
    wait: f64,
    /// Resources held while the activity runs: `(resource index, units)`.
    holdings: Vec<(usize, u64)>,
}

/// An activity waiting in the shared FIFO queue for its resource requirements: one option from each group, all at once.
#[derive(Clone, Debug)]
struct PendingActivity {
    host: usize,
    token: Token,
    arrival_time: f64,
    service: f64,
    /// Resolved requirement groups: all groups are needed and each group is a list of alternative `(resource index, units)`.
    groups: Vec<Vec<(usize, u64)>>,
}

/// A Level 3 resource: capacity in units and accumulated busy/wait statistics.
#[derive(Clone, Debug)]
struct ResourceRuntime {
    id: String,
    name: String,
    capacity: u64,
    fixed_cost: f64,
    hourly_cost: f64,
    calendar: Option<Calendar>,
    busy: u64,
    busy_time: f64,
    acquisitions: u64,
    activities: Vec<String>,
    wait: StatsAcc,
}

impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.time.total_cmp(&other.time) == Ordering::Equal && self.seq == other.seq
    }
}
impl Eq for Event {}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed for the max-heap of BinaryHeap: the earliest time, then the earliest event, comes out first.
        other.time.total_cmp(&self.time).then_with(|| other.seq.cmp(&self.seq))
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct StatsAcc {
    count: u64,
    min: f64,
    max: f64,
    sum: f64,
    mean: f64,
    /// Sum of squared deviations from the running mean (Welford's algorithm).
    m2: f64,
}

impl StatsAcc {
    fn add(&mut self, value: f64) {
        if self.count == 0 {
            self.min = value;
            self.max = value;
        } else {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
        self.count += 1;
        self.sum += value;
        let delta = value - self.mean;
        self.mean += delta / self.count as f64;
        let delta_after = value - self.mean;
        self.m2 += delta * delta_after;
    }

    fn finish(&self) -> Option<Stats> {
        (self.count > 0).then(|| Stats {
            count: self.count,
            min: self.min,
            max: self.max,
            mean: self.mean,
            std_dev: (self.m2 / self.count as f64).max(0.0).sqrt(),
            sum: self.sum,
        })
    }
}

struct Runner<'a, 'c> {
    graph: &'a ProcessGraph,
    weights: &'a GatewayWeights,
    parameters: &'a Parameters,
    control: &'c mut dyn FnMut(SimulationProgress) -> bool,
    events: u64,
    options: Level2Options,
    rng: Rng,
    heap: BinaryHeap<Event>,
    seq: u64,
    flow_counts: Vec<u64>,
    visits: Vec<u64>,
    waits: Vec<StatsAcc>,
    services: Vec<StatsAcc>,
    activity_throughput: Vec<StatsAcc>,
    stuck: Vec<u64>,
    stuck_reason: Vec<Option<&'static str>>,
    /// At a parallel gateway with several incoming flows: for each incoming flow, the start times of the tokens waiting on it.
    pending: Vec<Vec<VecDeque<f64>>>,
    /// Tokens waiting at an inclusive join, by activation group.
    inclusive_pending: Vec<HashMap<u64, Vec<Token>>>,
    next_group: u64,
    /// For each host activity, the timer boundary events attached to it.
    boundary_hosts: Vec<Vec<usize>>,
    /// Active timed host activities that have boundary timers scheduled, by instance id.
    host_instances: HashMap<u64, HostInstance>,
    next_instance: u64,
    /// Level 3 resources and the requirement groups each node claims.
    resources: Vec<ResourceRuntime>,
    /// Level 4 simulation start date and time, anchoring calendars to local dates.
    start: SimulationStart,
    /// For each node with a resource requirement: groups that are all needed, each listing alternative `(resource index, units)`.
    requirements_for_node: Vec<Option<Vec<Vec<(usize, u64)>>>>,
    /// Activities waiting for their requirements; served strictly in arrival order (FIFO), all-or-nothing.
    pending_activities: VecDeque<PendingActivity>,
    activity_fixed_costs: Vec<f64>,
    activity_fixed_total: f64,
    horizon: f64,
    loop_counts: Vec<u64>,
    generation: u64,
    live_tokens: i64,
    message_pending: Vec<u64>,
    message_waiting: Vec<Vec<Token>>,
    signal_waiting: HashMap<String, Vec<(usize, Token)>>,
    created: u64,
    finished: u64,
    process_throughput: StatsAcc,
    last_finish: Option<f64>,
}

impl<'a, 'c> Runner<'a, 'c> {
    fn new(
        graph: &'a ProcessGraph,
        weights: &'a GatewayWeights,
        parameters: &'a Parameters,
        options: Level2Options,
        use_calendars: bool,
        control: &'c mut dyn FnMut(SimulationProgress) -> bool,
    ) -> Self {
        let count = graph.nodes.len();
        let pending = graph
            .nodes
            .iter()
            .map(|node| {
                if matches!(node.kind, NodeKind::ParallelGateway) && node.incoming.len() > 1 {
                    vec![VecDeque::new(); node.incoming.len()]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let mut boundary_hosts: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (boundary, node) in graph.nodes.iter().enumerate() {
            if let NodeKind::Boundary { host, .. } = node.kind {
                boundary_hosts[host].push(boundary);
            }
        }
        let resources: Vec<ResourceRuntime> = parameters
            .resources
            .values()
            .map(|resource| ResourceRuntime {
                id: resource.id.clone(),
                name: resource.name.clone(),
                capacity: resource.capacity,
                fixed_cost: resource.fixed_cost,
                hourly_cost: resource.hourly_cost,
                calendar: if use_calendars { resource.calendar.clone() } else { None },
                busy: 0,
                busy_time: 0.0,
                acquisitions: 0,
                activities: Vec::new(),
                wait: StatsAcc::default(),
            })
            .collect();
        let resource_by_id: HashMap<&str, usize> = resources.iter().enumerate().map(|(index, resource)| (resource.id.as_str(), index)).collect();
        let mut requirements_for_node: Vec<Option<Vec<Vec<(usize, u64)>>>> = vec![None; count];
        for (activity, required) in &parameters.resource_assignments {
            if required.is_empty() {
                continue;
            }
            let Some(node_index) = graph.nodes.iter().position(|node| &node.id == activity) else { continue };
            let resolved: Option<Vec<Vec<(usize, u64)>>> = required
                .iter()
                .map(|group| group.iter().map(|need: &ResourceNeed| resource_by_id.get(need.resource.as_str()).map(|&index| (index, need.quantity))).collect())
                .collect();
            if let Some(resolved) = resolved {
                requirements_for_node[node_index] = Some(resolved);
            }
        }
        let mut activity_fixed_costs = vec![0.0; count];
        for (activity, cost) in &parameters.activity_fixed_costs {
            if let Some(node_index) = graph.nodes.iter().position(|node| &node.id == activity) {
                activity_fixed_costs[node_index] = *cost;
            }
        }
        Self {
            graph,
            weights,
            parameters,
            control,
            events: 0,
            options,
            rng: Rng::seeded(options.seed),
            heap: BinaryHeap::new(),
            seq: 0,
            flow_counts: vec![0; graph.flows.len()],
            visits: vec![0; count],
            waits: vec![StatsAcc::default(); count],
            services: vec![StatsAcc::default(); count],
            activity_throughput: vec![StatsAcc::default(); count],
            stuck: vec![0; count],
            stuck_reason: vec![None; count],
            pending,
            inclusive_pending: (0..count).map(|_| HashMap::new()).collect(),
            next_group: 0,
            boundary_hosts,
            host_instances: HashMap::new(),
            next_instance: 0,
            resources,
            start: if use_calendars { parameters.simulation_start.unwrap_or_default() } else { SimulationStart::default() },
            requirements_for_node,
            pending_activities: VecDeque::new(),
            activity_fixed_costs,
            activity_fixed_total: 0.0,
            horizon: 0.0,
            loop_counts: loop_counts_for(graph, parameters),
            generation: 0,
            live_tokens: 0,
            message_pending: vec![0; count],
            message_waiting: (0..count).map(|_| Vec::new()).collect(),
            signal_waiting: HashMap::new(),
            created: 0,
            finished: 0,
            process_throughput: StatsAcc::default(),
            last_finish: None,
        }
    }

    fn report(&mut self, time: f64) -> Result<(), Error> {
        self.events += 1;
        let progress = SimulationProgress {
            simulated_time: if time.is_finite() { time.max(0.0) } else { 0.0 },
            tokens_created: self.created,
            tokens_finished: self.finished,
            events_processed: self.events,
        };
        if !(self.control)(progress) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }

    fn mark_stuck(&mut self, index: usize, reason: &'static str) {
        self.stuck[index] += 1;
        if self.live_tokens > 0 {
            self.live_tokens -= 1;
        }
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

    fn check_time(&self, element: &str, time: f64) -> Result<(), Error> {
        if !time.is_finite() || time > self.options.max_time {
            return Err(Error::TimeLimitReached { element: element.to_string(), limit: self.options.max_time });
        }
        Ok(())
    }

    fn schedule(&mut self, node: usize, token: Token, time: f64) -> Result<(), Error> {
        self.schedule_with(node, token, time, Purpose::Normal)
    }

    fn schedule_with(&mut self, node: usize, token: Token, time: f64, purpose: Purpose) -> Result<(), Error> {
        let element = self.graph.nodes[node].id.clone();
        self.check_time(&element, time)?;
        let seq = self.seq;
        self.seq += 1;
        let mut next = token.clone();
        next.at = node;
        self.heap.push(Event { time, seq, token: next, purpose });
        Ok(())
    }

    /// Sends `token` along one sequence flow at `time`: counts the flow and schedules the token at the target.
    fn send_along(&mut self, flow_index: usize, token: Token, time: f64) -> Result<(), Error> {
        self.flow_counts[flow_index] += 1;
        let target = self.graph.flows[flow_index].target;
        let mut next = token;
        next.via = Some(flow_index);
        self.schedule(target, next, time)
    }

    /// Sends `token` along the chosen outgoing flows of an inclusive split at `time` (the token is reused for the first flow).
    fn emit_selected(&mut self, source: usize, selected: &[usize], token: Token, time: f64) -> Result<(), Error> {
        if selected.is_empty() {
            self.mark_stuck(source, "no outgoing flow");
            return Ok(());
        }
        let mut flows = selected.iter().copied();
        if let Some(first) = flows.next() {
            self.send_along(first, token.clone(), time)?;
        }
        for flow_index in flows {
            self.created += 1;
            self.live_tokens += 1;
            let element = self.graph.nodes[source].id.clone();
            self.check_token_limit(&element)?;
            self.send_along(flow_index, token.clone(), time)?;
        }
        Ok(())
    }

    /// Sends `token` along every outgoing flow of `source` at `time` (the token is reused for the first flow; the others are forked).
    fn emit_all(&mut self, source: usize, token: Token, time: f64) -> Result<(), Error> {
        let outgoing = self.graph.nodes[source].outgoing.clone();
        if outgoing.is_empty() {
            self.mark_stuck(source, "no outgoing flow");
            return Ok(());
        }
        let mut flows = outgoing.into_iter();
        if let Some(first) = flows.next() {
            self.send_along(first, token.clone(), time)?;
        }
        for flow_index in flows {
            self.created += 1;
            self.live_tokens += 1;
            let element = self.graph.nodes[source].id.clone();
            self.check_token_limit(&element)?;
            self.send_along(flow_index, token.clone(), time)?;
        }
        Ok(())
    }

    /// Sends `token` to every entry start event of an embedded sub-process at `time` (the token is reused for the first entry).
    fn emit_entry(&mut self, source: usize, entry: &[usize], token: Token, time: f64) -> Result<(), Error> {
        let mut targets = entry.iter();
        if let Some(&first) = targets.next() {
            let mut next = token.clone();
            next.via = None;
            self.schedule(first, next, time)?;
        }
        for &target in targets {
            self.created += 1;
            self.live_tokens += 1;
            let element = self.graph.nodes[source].id.clone();
            self.check_token_limit(&element)?;
            let mut next = token.clone();
            next.via = None;
            self.schedule(target, next, time)?;
        }
        Ok(())
    }

    fn inclusive_gateway(&mut self, index: usize, default_flow: Option<usize>, mut token: Token, time: f64) -> Result<(), Error> {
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
                    if waiting.len() > 1 {
                        self.live_tokens = (self.live_tokens - (waiting.len() as i64 - 1)).max(0);
                    }
                    let start_time = waiting.iter().map(|item| item.start_time).fold(f64::INFINITY, f64::min);
                    let steps = waiting.iter().map(|item| item.steps).max().unwrap_or(0);
                    let mut released = waiting.into_iter().next().unwrap();
                    released.start_time = start_time;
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
            self.send_along(outgoing[0], token, time)?;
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
        self.emit_selected(index, &selected, token, time)
    }

    fn event_based_gateway(&mut self, index: usize, mut token: Token, time: f64) -> Result<(), Error> {
        let outgoing = self.graph.nodes[index].outgoing.clone();
        if outgoing.is_empty() {
            self.mark_stuck(index, "no outgoing flow");
            return Ok(());
        }
        let mut chosen: Option<(usize, f64)> = None;
        for flow_index in outgoing {
            let target = self.graph.flows[flow_index].target;
            let element = self.graph.nodes[target].id.clone();
            let wait = match self.parameters.durations.get(&element) {
                Some(duration) => duration.sample(&mut self.rng),
                None => 0.0,
            };
            if chosen.map_or(true, |(_, best)| wait < best) {
                chosen = Some((flow_index, wait));
            }
        }
        let (flow_index, wait) = chosen.expect("the event-based gateway has an outgoing flow");
        token.preset_service = Some(wait);
        self.send_along(flow_index, token, time)
    }

    fn deliver_message(&mut self, target: usize, time: f64) -> Result<(), Error> {
        if let Some(token) = self.message_waiting[target].pop() {
            self.emit_all(target, token, time)?;
        } else {
            self.message_pending[target] += 1;
        }
        Ok(())
    }

    fn message_throw(&mut self, index: usize, token: Token, time: f64) -> Result<(), Error> {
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
                self.deliver_message(target, time)?;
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
                self.deliver_message(target, time)?;
            }
        }
        self.emit_all(index, token, time)
    }

    fn signal_throw(&mut self, index: usize, token: Token, time: f64) -> Result<(), Error> {
        let key = match &self.graph.nodes[index].kind {
            NodeKind::Activity { event: EventBehavior::SignalThrow { key }, .. } => key.clone(),
            _ => String::new(),
        };
        let waiting = self.signal_waiting.remove(&key).unwrap_or_default();
        for (catch, waiting_token) in waiting {
            self.emit_all(catch, waiting_token, time)?;
        }
        self.emit_all(index, token, time)
    }

    fn link_throw(&mut self, index: usize, token: Token, time: f64) -> Result<(), Error> {
        let target = match &self.graph.nodes[index].kind {
            NodeKind::Activity { event: EventBehavior::LinkThrow { target: Some(target), .. }, .. } => *target,
            _ => {
                return Err(Error::InvalidModel {
                    element: self.graph.nodes[index].id.clone(),
                    message: format!("The link throw event \"{}\" has no matching link catch event.", self.graph.nodes[index].id),
                });
            }
        };
        let mut next = token;
        next.via = None;
        self.schedule(target, next, time)
    }

    fn start_timed_activity(&mut self, host: usize, token: Token, start_time: f64, wait: f64, service: f64, holdings: Vec<(usize, u64)>) -> Result<(), Error> {
        self.activity_fixed_total += self.activity_fixed_costs[host];
        let element = self.graph.nodes[host].id.clone();
        let finish = self.finish_time(host, &holdings, start_time, service)?;
        self.check_time(&element, finish)?;
        self.next_instance += 1;
        let instance = self.next_instance;
        self.host_instances.insert(instance, HostInstance { host, start_time, wait, holdings });
        self.schedule_with(host, token.clone(), finish, Purpose::ActivityFinish { instance })?;
        for boundary in self.boundary_hosts[host].clone() {
            let boundary_id = self.graph.nodes[boundary].id.clone();
            let boundary_wait = self
                .parameters
                .durations
                .get(&boundary_id)
                .ok_or_else(|| Error::InvalidParameter {
                    element: boundary_id.clone(),
                    message: "The timer boundary event has no waiting time; set its duration.".to_string(),
                })?
                .sample(&mut self.rng);
            let fire_time = start_time + boundary_wait;
            self.check_time(&boundary_id, fire_time)?;
            let mut fire_token = token.clone();
            fire_token.at = boundary;
            fire_token.via = None;
            fire_token.preset_service = None;
            self.schedule_with(boundary, fire_token, fire_time, Purpose::BoundaryTimer { instance, boundary })?;
        }
        Ok(())
    }

    /// Whether every held resource is open at `time` (a resource without a calendar is always open).
    fn holdings_open_at(&self, holdings: &[(usize, u64)], time: f64) -> bool {
        holdings.iter().all(|&(resource_index, _)| {
            self.resources[resource_index].calendar.as_ref().map_or(true, |calendar| calendar.is_open_at_from(self.start, time))
        })
    }

    /// Minutes of work possible for `holdings` between `begin` and `end` (all held resources open together).
    fn work_minutes(&self, holdings: &[(usize, u64)], begin: f64, end: f64) -> f64 {
        if holdings.is_empty() {
            return (end - begin).max(0.0);
        }
        let calendars: Vec<Option<&Calendar>> =
            holdings.iter().map(|&(resource_index, _)| self.resources[resource_index].calendar.as_ref()).collect();
        open_minutes_between_for_holdings(&calendars, self.start, begin, end)
    }

    /// The simulated time at which `service` work minutes after `start_time` are done for `holdings`, skipping periods in which
    /// any held resource is closed.
    fn finish_time(&self, host: usize, holdings: &[(usize, u64)], start_time: f64, service: f64) -> Result<f64, Error> {
        let calendars: Vec<Option<&Calendar>> =
            holdings.iter().map(|&(resource_index, _)| self.resources[resource_index].calendar.as_ref()).collect();
        advance_open_for_holdings(&calendars, self.start, start_time, service).ok_or_else(|| Error::InvalidParameter {
            element: self.graph.nodes[host].id.clone(),
            message: "The calendars of the resources held by the activity never overlap, so it cannot work.".to_string(),
        })
    }

    /// Chooses one option from each requirement group so that all chosen units fit together without exceeding any capacity and, at
    /// Level 4, every chosen resource is open at `time`. Options are tried in their listed order; a later group's choice can make an
    /// earlier choice backtrack to its next alternative. Returns the merged distinct `(resource index, units)` holdings.
    fn plan_requirement(&self, groups: &[Vec<(usize, u64)>], time: f64) -> Option<Vec<(usize, u64)>> {
        fn search(resources: &[ResourceRuntime], start: SimulationStart, groups: &[Vec<(usize, u64)>], index: usize, chosen: &mut Vec<(usize, u64)>, time: f64) -> bool {
            if index == groups.len() {
                return true;
            }
            for &(resource, quantity) in &groups[index] {
                let open = resources[resource].calendar.as_ref().map_or(true, |calendar| calendar.is_open_at_from(start, time));
                let already: u64 = chosen.iter().filter(|(held, _)| *held == resource).map(|(_, units)| *units).sum();
                if open && resources[resource].busy + already + quantity <= resources[resource].capacity {
                    chosen.push((resource, quantity));
                    if search(resources, start, groups, index + 1, chosen, time) {
                        return true;
                    }
                    chosen.pop();
                }
            }
            false
        }
        let mut chosen = Vec::new();
        if !search(&self.resources, self.start, groups, 0, &mut chosen, time) {
            return None;
        }
        let mut holdings: Vec<(usize, u64)> = Vec::new();
        for (resource, quantity) in chosen {
            match holdings.iter_mut().find(|(held, _)| *held == resource) {
                Some(entry) => entry.1 += quantity,
                None => holdings.push((resource, quantity)),
            }
        }
        Some(holdings)
    }

    /// Queues an activity for its requirement groups and starts as many waiting activities as the free capacity allows, strictly in
    /// arrival order. A waiting activity at the front blocks later ones while any of its required resources is short or closed.
    fn acquire_or_queue(&mut self, groups: Vec<Vec<(usize, u64)>>, host: usize, token: Token, time: f64, service: f64) -> Result<(), Error> {
        self.pending_activities.push_back(PendingActivity { host, token, arrival_time: time, service, groups });
        self.start_pending(time)
    }

    fn start_pending(&mut self, time: f64) -> Result<(), Error> {
        loop {
            let Some(front) = self.pending_activities.front().cloned() else { break };
            let Some(holdings) = self.plan_requirement(&front.groups, time) else {
                self.schedule_calendar_wake(&front, time)?;
                break;
            };
            debug_assert!(self.holdings_open_at(&holdings, time) || holdings.is_empty());
            let request = self.pending_activities.pop_front().expect("the front activity exists");
            let wait = (time - request.arrival_time).max(0.0);
            let activity_id = self.graph.nodes[request.host].id.clone();
            for &(resource_index, quantity) in &holdings {
                let resource = &mut self.resources[resource_index];
                resource.busy += quantity;
                resource.acquisitions += 1;
                if !resource.activities.iter().any(|id| id == &activity_id) {
                    resource.activities.push(activity_id.clone());
                }
                resource.wait.add(wait);
            }
            self.start_timed_activity(request.host, request.token, time, wait, request.service, holdings)?;
        }
        Ok(())
    }

    /// At Level 4, when the front queued activity cannot start because a resource option it asks for is closed, schedules one
    /// internal wake-up at the earliest next opening among those closed options so the queue is retried then.
    fn schedule_calendar_wake(&mut self, front: &PendingActivity, time: f64) -> Result<(), Error> {
        let mut wake: Option<f64> = None;
        let mut seen: Vec<usize> = Vec::new();
        for group in &front.groups {
            for &(resource_index, _) in group {
                if seen.contains(&resource_index) {
                    continue;
                }
                seen.push(resource_index);
                if let Some(calendar) = &self.resources[resource_index].calendar {
                    if !calendar.is_open_at_from(self.start, time) {
                        if let Some(next) = next_open_for_calendar(calendar, self.start, time) {
                            if next > time && wake.map_or(true, |current| next < current) {
                                wake = Some(next);
                            }
                        }
                    }
                }
            }
        }
        if let Some(wake_time) = wake {
            self.schedule_with(front.host, front.token.clone(), wake_time, Purpose::CalendarWake)?;
        }
        Ok(())
    }

    /// Releases the held units at the end of a service or on interruption, adding busy minutes for every unit held only while work
    /// was possible (all held resources open together).
    fn release_resources(&mut self, holdings: &[(usize, u64)], start_time: f64, end_time: f64) {
        if holdings.is_empty() {
            return;
        }
        let work = self.work_minutes(holdings, start_time, end_time);
        for &(resource_index, quantity) in holdings {
            let resource = &mut self.resources[resource_index];
            resource.busy = resource.busy.saturating_sub(quantity);
            resource.busy_time += work * quantity as f64;
        }
    }

    fn record_activity(&mut self, index: usize, wait: f64, service: f64) {
        self.waits[index].add(wait);
        self.services[index].add(service);
        self.activity_throughput[index].add(wait + service);
    }

    fn run(mut self) -> Result<(Level2Results, Vec<ResourceResult>, CostSummary), Error> {
        // Arrivals: the first token of each start event arrives at time 0; each further token arrives one sampled interval after the one
        // before it. Without an inter-arrival all trigger tokens arrive at time 0.
        for &start in &self.graph.starts {
            let id = self.graph.nodes[start].id.clone();
            let count = self.parameters.trigger_counts.get(&id).copied().unwrap_or(0);
            let mut arrival = 0.0;
            for index in 0..count {
                if index > 0 {
                    if let Some(interval) = self.parameters.inter_arrivals.get(&id) {
                        arrival += interval.sample(&mut self.rng);
                    }
                }
                self.created += 1;
                self.live_tokens += 1;
                self.check_token_limit(&id)?;
                self.check_time(&id, arrival)?;
                self.schedule(
                    start,
                    Token { at: start, via: None, steps: 0, start_time: arrival, activation: None, preset_service: None, generation: 0 },
                    arrival,
                )?;
                self.report(arrival)?;
            }
        }
        let trigger_tokens = self.created;
        let event_subprocesses: Vec<(usize, usize)> = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| match &node.kind {
                NodeKind::EventSubProcess { entry, .. } => entry.first().map(|&start| (index, start)),
                _ => None,
            })
            .collect();
        for (subprocess, start) in event_subprocesses {
            let id = self.graph.nodes[start].id.clone();
            let wait = match self.parameters.durations.get(&id) {
                Some(duration) => duration.sample(&mut self.rng),
                None => {
                    return Err(Error::InvalidParameter {
                        element: id.clone(),
                        message: "The timer event sub-process start event has no waiting time; set its duration.".to_string(),
                    });
                }
            };
            self.check_time(&id, wait)?;
            self.schedule_with(
                start,
                Token { at: start, via: None, steps: 0, start_time: wait, activation: None, preset_service: None, generation: self.generation },
                wait,
                Purpose::EventSubProcessTrigger { subprocess },
            )?;
            self.report(wait)?;
        }

        while let Some(event) = self.heap.pop() {
            let time = event.time;
            let mut token = event.token;
            if token.generation != self.generation {
                continue;
            }
            self.report(time)?;
            match event.purpose {
                Purpose::ActivityFinish { instance } => {
                    if let Some(state) = self.host_instances.remove(&instance) {
                        self.horizon = self.horizon.max(time);
                        let elapsed = (time - state.start_time).max(0.0);
                        self.record_activity(state.host, state.wait, elapsed);
                        self.emit_all(state.host, token, time)?;
                        self.release_resources(&state.holdings, state.start_time, time);
                        self.start_pending(time)?;
                    }
                    continue;
                }
                Purpose::BoundaryTimer { instance, boundary } => {
                    let Some(state) = self.host_instances.get(&instance).cloned() else { continue };
                    self.horizon = self.horizon.max(time);
                    if token.steps + 1 > self.options.max_steps {
                        return Err(Error::LimitReached {
                            element: self.graph.nodes[boundary].id.clone(),
                            limit: self.options.max_steps,
                            what: "steps for one token",
                        });
                    }
                    token.steps += 1;
                    token.at = boundary;
                    token.preset_service = None;
                    let interrupting = matches!(self.graph.nodes[boundary].kind, NodeKind::Boundary { interrupting: true, .. });
                    if interrupting {
                        self.host_instances.remove(&instance);
                        let elapsed = (time - state.start_time).max(0.0);
                        self.record_activity(state.host, state.wait, elapsed);
                        self.release_resources(&state.holdings, state.start_time, time);
                        self.start_pending(time)?;
                    } else {
                        self.created += 1;
                        self.live_tokens += 1;
                        let element = self.graph.nodes[boundary].id.clone();
                        self.check_token_limit(&element)?;
                    }
                    self.emit_all(boundary, token, time)?;
                    continue;
                }
                Purpose::EventSubProcessTrigger { subprocess } => {
                    if self.live_tokens <= 0 {
                        continue;
                    }
                    self.horizon = self.horizon.max(time);
                    let (entry, interrupting) = match &self.graph.nodes[subprocess].kind {
                        NodeKind::EventSubProcess { entry, interrupting } => (entry.clone(), *interrupting),
                        _ => continue,
                    };
                    let Some(&start) = entry.first() else { continue };
                    let start_id = self.graph.nodes[start].id.clone();
                    self.created += 1;
                    self.live_tokens += 1;
                    self.check_token_limit(&start_id)?;
                    if interrupting {
                        self.generation += 1;
                        let active: Vec<HostInstance> = self.host_instances.drain().map(|(_, state)| state).collect();
                        for state in active {
                            let elapsed = (time - state.start_time).max(0.0);
                            self.record_activity(state.host, state.wait, elapsed);
                            let work = self.work_minutes(&state.holdings, state.start_time, time);
                            for &(resource_index, quantity) in &state.holdings {
                                self.resources[resource_index].busy_time += work * quantity as f64;
                            }
                        }
                        for resource in &mut self.resources {
                            resource.busy = 0;
                        }
                        self.pending_activities.clear();
                        for pending in &mut self.pending {
                            for queue in pending {
                                queue.clear();
                            }
                        }
                        for pending in &mut self.inclusive_pending {
                            pending.clear();
                        }
                        self.live_tokens = 1;
                    }
                    token.generation = self.generation;
                    token.at = start;
                    token.via = None;
                    token.steps = 0;
                    token.start_time = time;
                    token.activation = None;
                    token.preset_service = None;
                    self.schedule(start, token, time)?;
                    continue;
                }
                Purpose::CalendarWake => {
                    if !self.pending_activities.is_empty() {
                        self.horizon = self.horizon.max(time);
                        self.start_pending(time)?;
                    }
                    continue;
                }
                Purpose::Normal => {
                    self.horizon = self.horizon.max(time);
                }
            }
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
                NodeKind::Start { .. } => self.emit_all(index, token, time)?,
                NodeKind::EventSubProcess { .. } => {
                    return Err(Error::InvalidModel {
                        element: self.graph.nodes[index].id.clone(),
                        message: format!(
                            "A token reached the event sub-process \"{}\" by a sequence flow; an event sub-process has no incoming sequence flow.",
                            self.graph.nodes[index].id
                        ),
                    });
                }
                NodeKind::Activity { kind, entry, standard_loop, event, .. } => {
                    self.visits[index] += 1;
                    if !entry.is_empty() {
                        self.record_activity(index, 0.0, 0.0);
                        self.emit_entry(index, &entry, token, time)?;
                    } else if event != EventBehavior::None {
                        self.record_activity(index, 0.0, 0.0);
                        let mut token = token;
                        token.preset_service = None;
                        match event {
                            EventBehavior::MessageCatch { .. } => {
                                if self.message_pending[index] > 0 {
                                    self.message_pending[index] -= 1;
                                    self.emit_all(index, token, time)?;
                                } else {
                                    self.message_waiting[index].push(token);
                                }
                            }
                            EventBehavior::SignalCatch { key } => {
                                self.signal_waiting.entry(key).or_default().push((index, token));
                            }
                            EventBehavior::MessageThrow { .. } => self.message_throw(index, token, time)?,
                            EventBehavior::SignalThrow { .. } => self.signal_throw(index, token, time)?,
                            EventBehavior::LinkThrow { .. } => self.link_throw(index, token, time)?,
                            EventBehavior::LinkCatch { .. } | EventBehavior::None => self.emit_all(index, token, time)?,
                        }
                    } else {
                        let element = self.graph.nodes[index].id.clone();
                        let preset = token.preset_service.take();
                        let loops = if standard_loop { self.loop_counts[index] } else { 1 };
                        let service = if is_intermediate_event(kind) {
                            match preset {
                                Some(service) => service,
                                None => match self.parameters.durations.get(&element) {
                                    Some(duration) => duration.sample(&mut self.rng),
                                    None => 0.0,
                                },
                            }
                        } else {
                            let duration = self.parameters.durations.get(&element).ok_or_else(|| Error::InvalidParameter {
                                element: element.clone(),
                                message: "The activity has no service time; set its duration.".to_string(),
                            })?;
                            let mut total = 0.0;
                            for _ in 0..loops {
                                total += duration.sample(&mut self.rng);
                            }
                            total
                        };
                        if let Some(groups) = self.requirements_for_node[index].clone() {
                            self.acquire_or_queue(groups, index, token, time, service)?;
                        } else {
                            self.start_timed_activity(index, token, time, 0.0, service, Vec::new())?;
                        }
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
                        Some(flow_index) => self.send_along(flow_index, token, time)?,
                        None => self.mark_stuck(index, "no outgoing flow"),
                    }
                }
                NodeKind::InclusiveGateway { default_flow } => self.inclusive_gateway(index, default_flow, token, time)?,
                NodeKind::EventBasedGateway => self.event_based_gateway(index, token, time)?,
                NodeKind::Boundary { .. } => {
                    return Err(Error::InvalidModel {
                        element: self.graph.nodes[index].id.clone(),
                        message: format!(
                            "A token reached the boundary event \"{}\" by a sequence flow; boundary events are triggered from their attached activity.",
                            self.graph.nodes[index].id
                        ),
                    });
                }
                NodeKind::ParallelGateway => {
                    let incoming = self.graph.nodes[index].incoming.clone();
                    if incoming.len() <= 1 {
                        self.emit_all(index, token, time)?;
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
                        self.pending[index][position].push_back(token.start_time);
                        if self.pending[index].iter().all(|queue| !queue.is_empty()) {
                            let mut earliest = token.start_time;
                            let mut consumed = 0i64;
                            for queue in &mut self.pending[index] {
                                if let Some(start_time) = queue.pop_front() {
                                    earliest = earliest.min(start_time);
                                    consumed += 1;
                                }
                            }
                            if consumed > 1 {
                                self.live_tokens = (self.live_tokens - (consumed - 1)).max(0);
                            }
                            token.start_time = earliest;
                            self.emit_all(index, token, time)?;
                        }
                    }
                }
                NodeKind::End { owner } => {
                    self.visits[index] += 1;
                    let event_subprocess_end = owner.is_some_and(|owner_index| matches!(self.graph.nodes[owner_index].kind, NodeKind::EventSubProcess { .. }));
                    match owner {
                        Some(owner_index) if !event_subprocess_end => self.emit_all(owner_index, token, time)?,
                        _ => {
                            self.finished += 1;
                            if self.live_tokens > 0 {
                                self.live_tokens -= 1;
                            }
                            self.process_throughput.add(time - token.start_time);
                            self.last_finish = Some(self.last_finish.map_or(time, |last| last.max(time)));
                        }
                    }
                }
            }
        }

        for (index, pending) in self.pending.iter().enumerate() {
            let waiting: u64 = pending.iter().map(|queue| queue.len() as u64).sum();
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
        let activities: Vec<ActivityTimeResult> = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| match &node.kind {
                NodeKind::Activity { kind, .. } => Some(ActivityTimeResult {
                    id: node.id.clone(),
                    name: node.name.clone(),
                    kind,
                    tokens: self.visits[index],
                    wait: self.waits[index].finish(),
                    service: self.services[index].finish(),
                    throughput: self.activity_throughput[index].finish(),
                }),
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
        let total_wait: f64 = activities.iter().filter_map(|activity| activity.wait.as_ref()).map(|stats| stats.sum).sum();
        let mut resource_results: Vec<ResourceResult> = self
            .resources
            .iter()
            .map(|resource| {
                let open_minutes = match &resource.calendar {
                    Some(calendar) => calendar.open_minutes_between_from(self.start, 0.0, self.horizon),
                    None => self.horizon,
                };
                let available = open_minutes * resource.capacity as f64;
                let busy_time = resource.busy_time.min(available);
                let idle_time = (available - busy_time).max(0.0);
                let utilization = if available > 0.0 { busy_time / available * 100.0 } else { 0.0 };
                let fixed_cost = resource.capacity as f64 * resource.fixed_cost;
                let unit_cost = busy_time / 60.0 * resource.hourly_cost;
                ResourceResult {
                    id: resource.id.clone(),
                    name: resource.name.clone(),
                    capacity: resource.capacity,
                    available_time: available,
                    busy_time,
                    idle_time,
                    utilization,
                    calendar: resource.calendar.as_ref().map(|calendar| calendar.text().to_string()),
                    acquisitions: resource.acquisitions,
                    bottleneck_rank: None,
                    activities: resource.activities.clone(),
                    wait: resource.wait.finish(),
                    fixed_cost,
                    hourly_cost: resource.hourly_cost,
                    unit_cost,
                    total_cost: fixed_cost + unit_cost,
                }
            })
            .collect();
        // Rank the resources that were acquired at least once: highest utilisation first, then highest waiting total, then highest busy
        // time, then id ascending. Unused resources are not ranked.
        let mut ranked: Vec<usize> = resource_results.iter().enumerate().filter(|(_, resource)| resource.acquisitions > 0).map(|(index, _)| index).collect();
        ranked.sort_by(|&a, &b| {
            let left = &resource_results[a];
            let right = &resource_results[b];
            let left_wait = left.wait.as_ref().map_or(0.0, |stats| stats.sum);
            let right_wait = right.wait.as_ref().map_or(0.0, |stats| stats.sum);
            right
                .utilization
                .total_cmp(&left.utilization)
                .then_with(|| right_wait.total_cmp(&left_wait))
                .then_with(|| right.busy_time.total_cmp(&left.busy_time))
                .then_with(|| left.id.cmp(&right.id))
        });
        for (position, index) in ranked.into_iter().enumerate() {
            resource_results[index].bottleneck_rank = Some(position as u64 + 1);
        }
        let resource_fixed_cost: f64 = resource_results.iter().map(|resource| resource.fixed_cost).sum();
        let resource_unit_cost: f64 = resource_results.iter().map(|resource| resource.unit_cost).sum();
        let activity_fixed_cost = self.activity_fixed_total;
        let total_fixed_cost = activity_fixed_cost + resource_fixed_cost;
        let total_unit_cost = resource_unit_cost;
        let costs = CostSummary {
            activity_fixed_cost,
            resource_fixed_cost,
            resource_unit_cost,
            total_fixed_cost,
            total_unit_cost,
            total_cost: total_fixed_cost + total_unit_cost,
        };

        Ok((
            Level2Results {
                seed: self.options.seed,
                trigger_tokens,
                tokens_created: self.created,
                finished_tokens: self.finished,
                unfinished_tokens,
                all_finished: unfinished_tokens == 0,
                throughput: self.process_throughput.finish(),
                makespan: self.last_finish,
                total_wait,
                flows,
                activities,
                end_events,
                stuck,
                notes: self.graph.notes.clone(),
            },
            resource_results,
            costs,
        ))
    }
}
