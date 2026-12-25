//! Process simulation core for LayoutCraft (docs/79-simulation.md).
//!
//! Pure code: no I/O, no clock and no threads, so it builds for the desktop app, the browser host and the MCP server alike and gives the same
//! result for the same input and seed (rule 9 of `AGENTS.md`). The first level built here is **process validation** (`level1`): tokens generated
//! at the start events travel through activities and gateways, routed by seeded probabilities, and the result counts what passed where.
//!
//! This is not a BPMN execution engine and makes no conformance claim. Unsupported constructs are refused with a plain error naming the
//! element; a run limit stops a loop instead of hanging.
#![forbid(unsafe_code)]

pub mod calendar;
pub mod distribution;
pub mod graph;
pub mod level1;
pub mod level2;
pub mod rng;

use std::collections::BTreeMap;
use std::fmt;

/// One resource option in an activity requirement: `quantity` units of `resource` (id in `Parameters::resources`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceNeed {
    pub resource: String,
    pub quantity: u64,
}

/// A resource definition for Levels 3 and 4: a shared pool of `capacity` units used by activities that claim it, with optional fixed
/// and hourly cost and an optional weekly availability calendar (Level 4; None is available 24/7).
#[derive(Clone, Debug, PartialEq)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub capacity: u64,
    /// Fixed cost charged once per capacity unit per run.
    pub fixed_cost: f64,
    /// Cost per busy hour, per busy capacity unit.
    pub hourly_cost: f64,
    /// Weekly availability for Level 4; None means always available (24/7).
    pub calendar: Option<Calendar>,
}

pub use calendar::{Calendar, SimulationStart, MINUTES_PER_DAY, MINUTES_PER_WEEK};
pub use distribution::{Distribution, DistributionError};
pub use graph::{EventBehavior, Flow, FlowKind, Node, NodeKind, ProcessGraph};
pub use level1::{
    simulate_level1, simulate_level1_processes, simulate_level1_processes_with_control, ActivityResult, EndEventResult, FlowResult,
    Level1Options, Level1Results, Stuck, DEFAULT_MAX_STEPS, DEFAULT_MAX_TOKENS, DEFAULT_SEED,
};
pub use level2::{
    simulate_level2, simulate_level2_processes, simulate_level2_processes_with_control, simulate_level3, simulate_level3_processes,
    simulate_level3_processes_with_control, simulate_level4, simulate_level4_processes, simulate_level4_processes_with_control,
    ActivityTimeResult, CostSummary, Level2Options, Level2Results, Level3Results, ResourceResult, Stats, DEFAULT_MAX_TIME,
};
pub use rng::Rng;

/// Progress of a running simulation, passed to an optional control callback; returning `false` from the callback stops the run with
/// `Error::Cancelled`. `simulated_time` is in minutes (always 0 at Level 1); `events_processed` counts tokens processed at Level 1 and
/// scheduled events processed at Levels 2 to 4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimulationProgress {
    pub simulated_time: f64,
    pub tokens_created: u64,
    pub tokens_finished: u64,
    pub events_processed: u64,
}

/// Why a simulation could not run, in words a person can act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// A parameter is missing, out of range or attached to an element where it is not used.
    InvalidParameter { element: String, message: String },
    /// The model uses a construct this version does not simulate.
    Unsupported { element: String, message: String },
    /// The model cannot be simulated as a process: no start or end event, a dangling flow, a sub-process without its entry or exit, ...
    InvalidModel { element: String, message: String },
    /// A run limit was reached: steps for one token, or tokens in all.
    LimitReached { element: String, limit: u64, what: &'static str },
    /// The simulated clock would pass the time limit, in minutes.
    TimeLimitReached { element: String, limit: f64 },
    /// The optional control callback returned false (or asked to stop) while the run was in progress.
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidParameter { element, message } | Error::Unsupported { element, message } | Error::InvalidModel { element, message } => {
                if element.is_empty() {
                    f.write_str(message)
                } else {
                    write!(f, "{message} ({element})")
                }
            }
            Error::LimitReached { element, limit, what } => {
                write!(f, "The simulation stopped at {element}: the limit of {limit} {what} was reached.")
            }
            Error::TimeLimitReached { element, limit } => {
                write!(f, "The simulation stopped at {element}: the limit of {limit} simulated minutes was reached.")
            }
            Error::Cancelled => f.write_str("The simulation was stopped."),
        }
    }
}

impl std::error::Error for Error {}

/// Simulation parameters, keyed by BPMN element id. The engine glue reads these from Shape Data rows (docs/79-simulation.md).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parameters {
    /// Tokens generated at each top-level start event (`SIM_TriggerCount`).
    pub trigger_counts: BTreeMap<String, u64>,
    /// Probability in percent, 0 to 100, on a sequence flow out of an exclusive gateway (`SIM_Probability`).
    pub probabilities: BTreeMap<String, f64>,
    /// Service time of each timed activity (Level 2, `SIM_Duration`).
    pub durations: BTreeMap<String, Distribution>,
    /// Interval between token arrivals at each top-level start event (Level 2, `SIM_InterArrival`).
    pub inter_arrivals: BTreeMap<String, Distribution>,
    /// How many times an activity with a standard loop marker runs for each token (`SIM_LoopCount`; required for standard loops).
    pub loop_counts: BTreeMap<String, u64>,
    /// Resource definitions for Level 3, by resource id.
    pub resources: BTreeMap<String, Resource>,
    /// Activity id to its resource requirement groups: every group is required (AND), and one option in each group is chosen (OR).
    /// A single group with one `ResourceNeed { resource, quantity: 1 }` is the simple one-resource claim.
    pub resource_assignments: BTreeMap<String, Vec<Vec<ResourceNeed>>>,
    /// Fixed cost per activity start for Level 3, by activity id.
    pub activity_fixed_costs: BTreeMap<String, f64>,
    /// Level 4 simulation start date and time (Monday 2024-01-01 00:00 when None), anchoring calendars to calendar dates.
    pub simulation_start: Option<SimulationStart>,
}

impl Parameters {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets how many tokens a top-level start event generates.
    pub fn with_trigger_count(mut self, start_event: impl Into<String>, count: u64) -> Self {
        self.set_trigger_count(start_event, count);
        self
    }

    /// Sets the probability (percent, 0 to 100) of a sequence flow out of an exclusive gateway.
    pub fn with_probability(mut self, flow: impl Into<String>, percent: f64) -> Self {
        self.set_probability(flow, percent);
        self
    }

    pub fn set_trigger_count(&mut self, start_event: impl Into<String>, count: u64) {
        self.trigger_counts.insert(start_event.into(), count);
    }

    pub fn set_probability(&mut self, flow: impl Into<String>, percent: f64) {
        self.probabilities.insert(flow.into(), percent);
    }

    /// Sets the service time of an activity (Level 2).
    pub fn with_duration(mut self, activity: impl Into<String>, duration: Distribution) -> Self {
        self.set_duration(activity, duration);
        self
    }

    /// Sets the interval between token arrivals at a top-level start event (Level 2).
    pub fn with_inter_arrival(mut self, start_event: impl Into<String>, interval: Distribution) -> Self {
        self.set_inter_arrival(start_event, interval);
        self
    }

    pub fn set_duration(&mut self, activity: impl Into<String>, duration: Distribution) {
        self.durations.insert(activity.into(), duration);
    }

    pub fn set_inter_arrival(&mut self, start_event: impl Into<String>, interval: Distribution) {
        self.inter_arrivals.insert(start_event.into(), interval);
    }

    /// Sets how many times an activity with a standard loop marker runs for each token.
    pub fn with_loop_count(mut self, activity: impl Into<String>, count: u64) -> Self {
        self.set_loop_count(activity, count);
        self
    }

    pub fn set_loop_count(&mut self, activity: impl Into<String>, count: u64) {
        self.loop_counts.insert(activity.into(), count);
    }

    /// Defines a resource with a capacity of at least 1 (Level 3).
    pub fn with_resource(mut self, id: impl Into<String>, name: impl Into<String>, capacity: u64) -> Self {
        self.set_resource(id, name, capacity);
        self
    }

    pub fn set_resource(&mut self, id: impl Into<String>, name: impl Into<String>, capacity: u64) {
        self.set_resource_details(id, name, capacity, 0.0, 0.0);
    }

    /// Defines a resource with capacity and fixed/hourly cost (Level 3).
    pub fn with_resource_details(mut self, id: impl Into<String>, name: impl Into<String>, capacity: u64, fixed_cost: f64, hourly_cost: f64) -> Self {
        self.set_resource_details(id, name, capacity, fixed_cost, hourly_cost);
        self
    }

    pub fn set_resource_details(&mut self, id: impl Into<String>, name: impl Into<String>, capacity: u64, fixed_cost: f64, hourly_cost: f64) {
        let id = id.into();
        let calendar = self.resources.get(&id).and_then(|resource| resource.calendar.clone());
        self.resources.insert(id.clone(), Resource { id, name: name.into(), capacity, fixed_cost, hourly_cost, calendar });
    }

    /// Sets the weekly availability calendar of a resource (Level 4).
    pub fn with_resource_calendar(mut self, id: impl Into<String>, calendar: Calendar) -> Self {
        self.set_resource_calendar(id, calendar);
        self
    }

    pub fn set_resource_calendar(&mut self, id: impl Into<String>, calendar: Calendar) {
        if let Some(resource) = self.resources.get_mut(&id.into()) {
            resource.calendar = Some(calendar);
        }
    }

    /// Removes the calendar of a resource, making it available 24/7 again (Level 4).
    pub fn clear_resource_calendar(&mut self, id: &str) {
        if let Some(resource) = self.resources.get_mut(id) {
            resource.calendar = None;
        }
    }

    /// Sets the Level 4 simulation start date and time (`SIM_StartDate`).
    pub fn with_simulation_start(mut self, start: SimulationStart) -> Self {
        self.set_simulation_start(start);
        self
    }

    pub fn set_simulation_start(&mut self, start: SimulationStart) {
        self.simulation_start = Some(start);
    }

    /// Sets a fixed cost charged once each time an activity starts service (Level 3).
    pub fn with_activity_fixed_cost(mut self, activity: impl Into<String>, cost: f64) -> Self {
        self.set_activity_fixed_cost(activity, cost);
        self
    }

    pub fn set_activity_fixed_cost(&mut self, activity: impl Into<String>, cost: f64) {
        self.activity_fixed_costs.insert(activity.into(), cost);
    }

    /// Makes an activity require all of the given resource ids, one unit each (AND; each resource is its own one-option group).
    pub fn with_resource_requirement(mut self, activity: impl Into<String>, resources: Vec<String>) -> Self {
        self.set_resource_requirement(activity, resources);
        self
    }

    pub fn set_resource_requirement(&mut self, activity: impl Into<String>, resources: Vec<String>) {
        let groups = resources.into_iter().map(|resource| vec![ResourceNeed { resource, quantity: 1 }]).collect();
        self.resource_assignments.insert(activity.into(), groups);
    }

    /// Sets the requirement groups of an activity directly: every group is required and any one option in each group is chosen (OR).
    pub fn with_resource_groups(mut self, activity: impl Into<String>, groups: Vec<Vec<ResourceNeed>>) -> Self {
        self.set_resource_groups(activity, groups);
        self
    }

    pub fn set_resource_groups(&mut self, activity: impl Into<String>, groups: Vec<Vec<ResourceNeed>>) {
        self.resource_assignments.insert(activity.into(), groups);
    }
}

/// Something the run did that the person should know and that is not an error (for example a call activity treated as an activity).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The id of the element it is about.
    pub element: String,
    pub message: String,
}
