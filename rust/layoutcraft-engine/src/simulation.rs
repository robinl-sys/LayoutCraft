//! Process simulation on the shown page (docs/79-simulation.md): the engine glue for `layoutcraft-sim`.
//!
//! The page is read as the BPMN model `export_bpmn` writes; the simulation parameters come from the `SIM_*` Shape Data rows of the drawn
//! elements (shapes and connectors). Every finding names the shape or connector it is about, so a host can select it; a reading or
//! simulation error leaves `results` empty and a note that is not an error never does. Nothing here changes the drawing.
use std::collections::{BTreeMap, HashMap, HashSet};

use layoutcraft_bpmn::model::{FlowContent, FlowItem, MessageFlow, NodeKind as BpmnNodeKind, Process};
use layoutcraft_sim::{CostSummary, Distribution, Error as SimError, Level1Options, Level2Options, Parameters, ResourceNeed};
use serde_json::{json, Value};

pub use layoutcraft_sim::{
    ActivityResult, ActivityTimeResult, EndEventResult, FlowResult, Level1Results, Level2Results, Level3Results, ResourceResult, SimulationProgress,
    Stats, Stuck,
};

use crate::bpmn::{column_letters, escape_html, xml_text, zip_parts};
use crate::Engine;

pub(crate) const KNOWN_ROWS: [&str; 8] = [
    "SIM_TriggerCount",
    "SIM_Probability",
    "SIM_Duration",
    "SIM_InterArrival",
    "SIM_LoopCount",
    "SIM_Resource",
    "SIM_ActivityCost",
    "SIM_StartDate",
];

/// Which simulation level to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulationLevel {
    /// Level 1: process validation (tokens through the process, no time).
    Validation,
    /// Level 2: time analysis (arrivals, service times, throughput time).
    Time,
    /// Level 3: resource analysis (Level 2 plus FIFO resource queues, waiting, busy/idle and utilisation).
    Resources,
    /// Level 4: calendar analysis (Level 3 with each resource's weekly availability calendar; resources without a calendar are 24/7).
    Calendars,
}

/// Options of a simulation run.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulationOptions {
    pub level: SimulationLevel,
    /// Seed of the random generator; the same seed and page give the same result.
    pub seed: u64,
    /// How many nodes one token may visit before the run stops.
    pub max_steps: u64,
    /// How many tokens the run may create in all before it stops.
    pub max_tokens: u64,
    /// The latest simulated time, in minutes (Level 2 and 3).
    pub max_time: f64,
}

impl Default for SimulationOptions {
    fn default() -> Self {
        Self {
            level: SimulationLevel::Validation,
            seed: layoutcraft_sim::DEFAULT_SEED,
            max_steps: layoutcraft_sim::DEFAULT_MAX_STEPS,
            max_tokens: layoutcraft_sim::DEFAULT_MAX_TOKENS,
            max_time: layoutcraft_sim::DEFAULT_MAX_TIME,
        }
    }
}

impl SimulationOptions {
    /// Options for Level 1 (process validation) with the default seed and limits.
    pub fn validation() -> Self {
        Self::default()
    }

    /// Options for Level 2 (time analysis) with the default seed and limits.
    pub fn time() -> Self {
        Self { level: SimulationLevel::Time, ..Self::default() }
    }

    /// Options for Level 3 (resource analysis) with the default seed and limits.
    pub fn resources() -> Self {
        Self { level: SimulationLevel::Resources, ..Self::default() }
    }

    /// Options for Level 4 (calendar analysis) with the default seed and limits.
    pub fn calendars() -> Self {
        Self { level: SimulationLevel::Calendars, ..Self::default() }
    }
}

/// One finding of a simulation: an error that stopped it, or a note.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulationIssue {
    /// "error" or "note".
    pub severity: &'static str,
    /// A short stable name of the kind of finding.
    pub rule: &'static str,
    pub message: String,
    /// The shape or connector on the page it is about, when there is one.
    pub shape: Option<String>,
}

/// The results of a run: Level 1, Level 2, Level 3 or Level 4.
#[derive(Clone, Debug, PartialEq)]
pub enum SimulationResults {
    Validation(Level1Results),
    Time(Level2Results),
    Resources(Level3Results),
    Calendars(Level3Results),
}

/// What a simulation run made: the results (None when an error stopped it) and the findings.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulationRun {
    pub level: SimulationLevel,
    pub seed: u64,
    pub results: Option<SimulationResults>,
    /// Errors (when `results` is None) and notes: what the export could not say, the parameters not used, things the simulation did in a plain way.
    pub issues: Vec<SimulationIssue>,
}

/// Aggregated time statistics of one activity across replications: each value is a per-run mean, aggregated over runs.
#[derive(Clone, Debug, PartialEq)]
pub struct ActivityReplicationStats {
    pub wait_mean: Option<Stats>,
    pub service_mean: Option<Stats>,
    pub throughput_mean: Option<Stats>,
}

/// Aggregated resource statistics across replications: each value is a per-run total or utilisation, aggregated over runs.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceReplicationStats {
    pub available_time: Stats,
    pub busy_time: Stats,
    pub utilization: Stats,
    pub total_cost: Stats,
}

/// Statistics of the key result cells across all replications of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulationAggregate {
    pub runs: u64,
    pub finished_tokens: Stats,
    pub unfinished_tokens: Stats,
    /// Over replications that finished (had a makespan); count may be below `runs`.
    pub makespan: Option<Stats>,
    /// Per-run throughput mean, aggregated over replications that had a throughput time.
    pub throughput_mean: Option<Stats>,
    /// Per-run total waiting time (Levels 2 to 4); None at Validation.
    pub total_wait: Option<Stats>,
    /// Per-run total cost (Levels 3 and 4); None at Levels 1 and 2.
    pub total_cost: Option<Stats>,
    /// Activity id to aggregated wait/service/throughput mean over replications.
    pub activities: BTreeMap<String, ActivityReplicationStats>,
    /// Resource id to aggregated available/busy/utilisation/total cost over replications.
    pub resources: BTreeMap<String, ResourceReplicationStats>,
}

/// A replicated run: the individual runs with seeds `seed, seed + 1, ...` and their aggregate when every run had results.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulationReplications {
    pub level: SimulationLevel,
    /// Base seed of replication 0.
    pub seed: u64,
    pub replications: u64,
    /// Scenario name when the run used a named scenario.
    pub scenario: Option<String>,
    pub runs: Vec<SimulationRun>,
    /// None when a run was stopped by an error finding (results missing).
    pub aggregate: Option<SimulationAggregate>,
}

/// Which part of the results a comparison cell belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonSection {
    Summary,
    Activity,
    Resource,
}

impl ComparisonSection {
    pub fn as_str(self) -> &'static str {
        match self {
            ComparisonSection::Summary => "summary",
            ComparisonSection::Activity => "activity",
            ComparisonSection::Resource => "resource",
        }
    }
}

/// One comparable result cell: a summary metric or one metric of an activity or resource, left and right values and whether they differ.
#[derive(Clone, Debug, PartialEq)]
pub struct ComparisonCell {
    pub section: ComparisonSection,
    /// Activity or resource id; None for summary cells.
    pub element: Option<String>,
    /// Activity or resource name when the page or scenario has one.
    pub name: Option<String>,
    /// Stable metric key, for example `makespanMean`, `throughputMean`, `serviceMean`, `utilizationMean`.
    pub metric: String,
    pub left: Option<f64>,
    pub right: Option<f64>,
    pub changed: bool,
}

/// One side of a scenario comparison: which scenario (None for the base drawing) and the settings used.
#[derive(Clone, Debug, PartialEq)]
pub struct ComparisonSide {
    pub scenario: Option<String>,
    pub level: SimulationLevel,
    pub seed: u64,
    pub replications: u64,
}

/// A two-sided what-if comparison of the key result cells of two scenarios (or the base drawing and a scenario).
#[derive(Clone, Debug, PartialEq)]
pub struct ScenarioComparison {
    pub left: ComparisonSide,
    pub right: ComparisonSide,
    pub cells: Vec<ComparisonCell>,
}

impl SimulationReplications {
    /// The first error finding of any replication, if one stopped a run.
    pub fn error(&self) -> Option<&SimulationIssue> {
        self.runs.iter().find_map(SimulationRun::error)
    }

    fn level_name(&self) -> &'static str {
        level_name(self.level)
    }

    /// The replicated run as JSON: `{level, seed, scenario, replications, runs[], aggregate}`.
    pub fn to_json(&self) -> Value {
        json!({
            "level": self.level_name(),
            "seed": self.seed,
            "scenario": self.scenario,
            "replications": self.replications,
            "runs": self.runs.iter().map(SimulationRun::to_json).collect::<Vec<_>>(),
            "aggregate": self.aggregate.as_ref().map(aggregate_json),
        })
    }
}

fn level_name(level: SimulationLevel) -> &'static str {
    match level {
        SimulationLevel::Validation => "validation",
        SimulationLevel::Time => "time",
        SimulationLevel::Resources => "resources",
        SimulationLevel::Calendars => "calendars",
    }
}

fn stats_from(values: &[f64]) -> Option<Stats> {
    if values.is_empty() {
        return None;
    }
    let count = values.len() as u64;
    let mut min = values[0];
    let mut max = values[0];
    let mut sum = 0.0;
    for &value in values {
        min = min.min(value);
        max = max.max(value);
        sum += value;
    }
    let mean = sum / count as f64;
    let variance = values.iter().map(|value| (value - mean) * (value - mean)).sum::<f64>() / count as f64;
    Some(Stats { count, min, max, mean, std_dev: variance.max(0.0).sqrt(), sum })
}

fn aggregate_json(aggregate: &SimulationAggregate) -> Value {
    let activities: serde_json::Map<String, Value> = aggregate
        .activities
        .iter()
        .map(|(id, stats)| {
            (
                id.clone(),
                json!({
                    "waitMean": stats_json(stats.wait_mean.as_ref()),
                    "serviceMean": stats_json(stats.service_mean.as_ref()),
                    "throughputMean": stats_json(stats.throughput_mean.as_ref()),
                }),
            )
        })
        .collect();
    let resources: serde_json::Map<String, Value> = aggregate
        .resources
        .iter()
        .map(|(id, stats)| {
            (
                id.clone(),
                json!({
                    "availableTime": stats_json(Some(&stats.available_time)),
                    "busyTime": stats_json(Some(&stats.busy_time)),
                    "utilization": stats_json(Some(&stats.utilization)),
                    "totalCost": stats_json(Some(&stats.total_cost)),
                }),
            )
        })
        .collect();
    json!({
        "runs": aggregate.runs,
        "finishedTokens": stats_json(Some(&aggregate.finished_tokens)),
        "unfinishedTokens": stats_json(Some(&aggregate.unfinished_tokens)),
        "makespan": stats_json(aggregate.makespan.as_ref()),
        "throughputMean": stats_json(aggregate.throughput_mean.as_ref()),
        "totalWait": stats_json(aggregate.total_wait.as_ref()),
        "totalCost": stats_json(aggregate.total_cost.as_ref()),
        "activities": Value::Object(activities),
        "resources": Value::Object(resources),
    })
}

fn aggregate_replications(runs: &[SimulationRun]) -> Option<SimulationAggregate> {
    if runs.is_empty() || runs.iter().any(|run| run.results.is_none()) {
        return None;
    }
    let mut finished: Vec<f64> = Vec::new();
    let mut unfinished: Vec<f64> = Vec::new();
    let mut makespans: Vec<f64> = Vec::new();
    let mut throughput_means: Vec<f64> = Vec::new();
    let mut total_waits: Vec<f64> = Vec::new();
    let mut wait_supported = true;
    let mut total_costs: Vec<f64> = Vec::new();
    let mut cost_supported = true;
    let mut activity_values: BTreeMap<String, (Vec<f64>, Vec<f64>, Vec<f64>)> = BTreeMap::new();
    let mut resource_values: BTreeMap<String, (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>)> = BTreeMap::new();
    for run in runs {
        match run.results.as_ref()? {
            SimulationResults::Validation(results) => {
                finished.push(results.finished_tokens as f64);
                unfinished.push(results.unfinished_tokens as f64);
                wait_supported = false;
                cost_supported = false;
            }
            SimulationResults::Time(results) => {
                finished.push(results.finished_tokens as f64);
                unfinished.push(results.unfinished_tokens as f64);
                if let Some(makespan) = results.makespan {
                    makespans.push(makespan);
                }
                if let Some(throughput) = &results.throughput {
                    throughput_means.push(throughput.mean);
                }
                total_waits.push(results.total_wait);
                cost_supported = false;
                for activity in &results.activities {
                    let entry = activity_values.entry(activity.id.clone()).or_default();
                    if let Some(stats) = &activity.wait {
                        entry.0.push(stats.mean);
                    }
                    if let Some(stats) = &activity.service {
                        entry.1.push(stats.mean);
                    }
                    if let Some(stats) = &activity.throughput {
                        entry.2.push(stats.mean);
                    }
                }
            }
            SimulationResults::Resources(results) | SimulationResults::Calendars(results) => {
                finished.push(results.time.finished_tokens as f64);
                unfinished.push(results.time.unfinished_tokens as f64);
                if let Some(makespan) = results.time.makespan {
                    makespans.push(makespan);
                }
                if let Some(throughput) = &results.time.throughput {
                    throughput_means.push(throughput.mean);
                }
                total_waits.push(results.time.total_wait);
                total_costs.push(results.costs.total_cost);
                for activity in &results.time.activities {
                    let entry = activity_values.entry(activity.id.clone()).or_default();
                    if let Some(stats) = &activity.wait {
                        entry.0.push(stats.mean);
                    }
                    if let Some(stats) = &activity.service {
                        entry.1.push(stats.mean);
                    }
                    if let Some(stats) = &activity.throughput {
                        entry.2.push(stats.mean);
                    }
                }
                for resource in &results.resources {
                    let entry = resource_values.entry(resource.id.clone()).or_default();
                    entry.0.push(resource.available_time);
                    entry.1.push(resource.busy_time);
                    entry.2.push(resource.utilization);
                    entry.3.push(resource.total_cost);
                }
            }
        }
    }
    let activities: BTreeMap<String, ActivityReplicationStats> = activity_values
        .into_iter()
        .map(|(id, (wait, service, throughput))| {
            (
                id,
                ActivityReplicationStats {
                    wait_mean: stats_from(&wait),
                    service_mean: stats_from(&service),
                    throughput_mean: stats_from(&throughput),
                },
            )
        })
        .collect();
    let resources: BTreeMap<String, ResourceReplicationStats> = resource_values
        .into_iter()
        .filter_map(|(id, (available, busy, utilization, total_cost))| {
            Some((
                id,
                ResourceReplicationStats {
                    available_time: stats_from(&available)?,
                    busy_time: stats_from(&busy)?,
                    utilization: stats_from(&utilization)?,
                    total_cost: stats_from(&total_cost)?,
                },
            ))
        })
        .collect();
    Some(SimulationAggregate {
        runs: runs.len() as u64,
        finished_tokens: stats_from(&finished)?,
        unfinished_tokens: stats_from(&unfinished)?,
        makespan: stats_from(&makespans),
        throughput_mean: stats_from(&throughput_means),
        total_wait: if wait_supported { stats_from(&total_waits) } else { None },
        total_cost: if cost_supported { stats_from(&total_costs) } else { None },
        activities,
        resources,
    })
}

impl SimulationIssue {
    pub fn to_json(&self) -> Value {
        json!({"severity": self.severity, "rule": self.rule, "message": self.message, "shape": self.shape})
    }
}

fn stats_json(stats: Option<&Stats>) -> Value {
    match stats {
        Some(stats) => json!({
            "count": stats.count, "min": stats.min, "max": stats.max, "mean": stats.mean,
            "stdDev": stats.std_dev, "sum": stats.sum,
        }),
        None => Value::Null,
    }
}

fn flows_json(flows: &[FlowResult]) -> Value {
    Value::Array(
        flows
            .iter()
            .map(|flow| json!({"id": flow.id, "name": flow.name, "source": flow.source, "target": flow.target, "tokens": flow.tokens}))
            .collect(),
    )
}

fn end_events_json(end_events: &[EndEventResult]) -> Value {
    Value::Array(end_events.iter().map(|end| json!({"id": end.id, "name": end.name, "tokens": end.tokens})).collect())
}

fn stuck_json(stuck: &[Stuck]) -> Value {
    Value::Array(stuck.iter().map(|item| json!({"element": item.element, "name": item.name, "tokens": item.tokens, "reason": item.reason})).collect())
}

fn notes_json(notes: &[layoutcraft_sim::Note]) -> Value {
    Value::Array(notes.iter().map(|note| json!({"element": note.element, "message": note.message})).collect())
}

fn resources_json(resources: &[ResourceResult]) -> Value {
    Value::Array(
        resources
            .iter()
            .map(|resource| {
                json!({
                    "id": resource.id, "name": resource.name, "capacity": resource.capacity,
                    "availableTime": resource.available_time, "calendar": resource.calendar,
                    "busyTime": resource.busy_time, "idleTime": resource.idle_time,
                    "utilization": resource.utilization, "acquisitions": resource.acquisitions,
                    "bottleneckRank": resource.bottleneck_rank, "activities": resource.activities,
                    "wait": stats_json(resource.wait.as_ref()),
                    "fixedCost": resource.fixed_cost, "hourlyCost": resource.hourly_cost,
                    "unitCost": resource.unit_cost, "totalCost": resource.total_cost,
                })
            })
            .collect(),
    )
}

fn costs_json(costs: &CostSummary) -> Value {
    json!({
        "activityFixed": costs.activity_fixed_cost,
        "resourceFixed": costs.resource_fixed_cost,
        "resourceUnit": costs.resource_unit_cost,
        "totalFixed": costs.total_fixed_cost,
        "totalUnit": costs.total_unit_cost,
        "total": costs.total_cost,
    })
}

fn time_results_json(level: &str, results: &Level2Results) -> Value {
    json!({
        "level": level,
        "triggerTokens": results.trigger_tokens,
        "tokensCreated": results.tokens_created,
        "finishedTokens": results.finished_tokens,
        "unfinishedTokens": results.unfinished_tokens,
        "allFinished": results.all_finished,
        "throughput": stats_json(results.throughput.as_ref()),
        "makespan": results.makespan,
        "totalWait": results.total_wait,
        "flows": flows_json(&results.flows),
        "activities": results.activities.iter().map(|activity: &ActivityTimeResult| json!({
            "id": activity.id, "name": activity.name, "kind": activity.kind, "tokens": activity.tokens,
            "wait": stats_json(activity.wait.as_ref()), "service": stats_json(activity.service.as_ref()),
            "throughput": stats_json(activity.throughput.as_ref())
        })).collect::<Vec<_>>(),
        "endEvents": end_events_json(&results.end_events),
        "stuck": stuck_json(&results.stuck),
        "notes": notes_json(&results.notes),
    })
}

impl SimulationResults {
    /// The results as JSON (camelCase keys): the fields of the Level 1, Level 2 or Level 3 results, without the seed and findings that wrap them.
    pub fn to_json(&self) -> Value {
        match self {
            SimulationResults::Validation(results) => json!({
                "level": "validation",
                "triggerTokens": results.trigger_tokens,
                "tokensCreated": results.tokens_created,
                "finishedTokens": results.finished_tokens,
                "unfinishedTokens": results.unfinished_tokens,
                "allFinished": results.all_finished,
                "flows": flows_json(&results.flows),
                "activities": results.activities.iter().map(|activity: &ActivityResult| json!({
                    "id": activity.id, "name": activity.name, "kind": activity.kind, "tokens": activity.tokens
                })).collect::<Vec<_>>(),
                "endEvents": end_events_json(&results.end_events),
                "stuck": stuck_json(&results.stuck),
                "notes": notes_json(&results.notes),
            }),
            SimulationResults::Time(results) => time_results_json("time", results),
            SimulationResults::Resources(results) => {
                let mut value = time_results_json("resources", &results.time);
                if let Some(map) = value.as_object_mut() {
                    map.insert("resources".to_string(), resources_json(&results.resources));
                    map.insert("cost".to_string(), costs_json(&results.costs));
                }
                value
            }
            SimulationResults::Calendars(results) => {
                let mut value = time_results_json("calendars", &results.time);
                if let Some(map) = value.as_object_mut() {
                    map.insert("resources".to_string(), resources_json(&results.resources));
                    map.insert("cost".to_string(), costs_json(&results.costs));
                }
                value
            }
        }
    }
}

impl SimulationRun {
    /// The first error that stopped the run, if it did not produce results.
    pub fn error(&self) -> Option<&SimulationIssue> {
        self.issues.iter().find(|issue| issue.severity == "error")
    }

    /// Whether the run was stopped by its control callback (`Error::Cancelled`): its only error finding has rule `cancelled`.
    pub fn cancelled(&self) -> bool {
        self.error().is_some_and(|issue| issue.rule == "cancelled")
    }

    /// Shapes or connectors named by error findings (missing or invalid data), in finding order and each listed once: what a host
    /// can frame on the drawing in a read-only simulation view. Notes and errors without a shape are not included.
    pub fn error_shapes(&self) -> Vec<String> {
        let mut shapes: Vec<String> = Vec::new();
        for issue in self.issues.iter().filter(|issue| issue.severity == "error") {
            if let Some(shape) = &issue.shape {
                if !shapes.iter().any(|known| known == shape) {
                    shapes.push(shape.clone());
                }
            }
        }
        shapes
    }

    pub fn level_name(&self) -> &'static str {
        level_name(self.level)
    }

    /// The run as JSON: `{level, seed, results (null when an error finding stopped it), issues}`. The MCP tool `simulate_page` returns this.
    pub fn to_json(&self) -> Value {
        json!({
            "level": self.level_name(),
            "seed": self.seed,
            "results": self.results.as_ref().map(SimulationResults::to_json),
            "issues": self.issues.iter().map(SimulationIssue::to_json).collect::<Vec<_>>(),
        })
    }

    /// The results as CSV text (CRLF lines), for Export CSV; None when the run has no results.
    pub fn to_csv(&self, page_name: &str, scenario: &str) -> Option<String> {
        let tables = result_tables(self, page_name, scenario).ok()?;
        let write = |out: &mut String, table: &ResultTable| {
            sim_csv_row(out, &table.header);
            for row in &table.rows {
                sim_csv_row(out, row);
            }
        };
        let named = |name: &str| tables.iter().find(|table| table.name == name);
        let mut out = String::new();
        if let Some(summary) = named("Summary") {
            write(&mut out, summary);
            out.push_str("\r\n");
        }
        if let Some(activities) = named("Activities") {
            sim_csv_row(&mut out, &["Activities".to_string()]);
            write(&mut out, activities);
            out.push_str("\r\n");
        }
        if let (Some(resources), Some(costs)) = (named("Resources"), named("Costs")) {
            sim_csv_row(&mut out, &["Resources".to_string()]);
            write(&mut out, resources);
            out.push_str("\r\n");
            sim_csv_row(&mut out, &["Costs".to_string()]);
            write(&mut out, costs);
            out.push_str("\r\n");
        }
        if let Some(flows) = named("Sequence flows") {
            sim_csv_row(&mut out, &["Sequence flows".to_string()]);
            write(&mut out, flows);
            out.push_str("\r\n");
        }
        if let Some(end_events) = named("End events") {
            sim_csv_row(&mut out, &["End events".to_string()]);
            write(&mut out, end_events);
        }
        if let Some(unfinished) = named("Unfinished tokens") {
            out.push_str("\r\n");
            sim_csv_row(&mut out, &["Unfinished tokens".to_string()]);
            write(&mut out, unfinished);
        }
        if let Some(notes) = named("Notes") {
            out.push_str("\r\n");
            sim_csv_row(&mut out, &["Notes".to_string()]);
            write(&mut out, notes);
        }
        Some(out)
    }

    /// The results as an Excel workbook (`.xlsx`): one sheet per result table (Summary, Activities, Resources, Costs, Sequence flows,
    /// End events, Unfinished tokens, Notes where present) with the same columns as the CSV; Err when the run has no results.
    /// Text cells only, so nothing in it is a formula.
    pub fn to_xlsx(&self, page_name: &str, scenario: &str) -> Result<Vec<u8>, String> {
        let tables = result_tables(self, page_name, scenario)?;
        let sheets: Vec<(String, Vec<Vec<String>>)> = tables
            .into_iter()
            .map(|table| {
                let mut rows = Vec::with_capacity(table.rows.len() + 1);
                rows.push(table.header);
                rows.extend(table.rows);
                (table.name.to_string(), rows)
            })
            .collect();
        simulation_xlsx(&sheets)
    }
}

struct ResultTable {
    name: &'static str,
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn sim_num(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn sim_csv_field(value: &str) -> String {
    if value.contains(['"', ',', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn sim_csv_row(out: &mut String, fields: &[String]) {
    out.push_str(&fields.iter().map(|field| sim_csv_field(field)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
}

fn sim_stat_fields(stats: Option<&Stats>) -> [String; 6] {
    match stats {
        Some(stats) => [
            stats.count.to_string(),
            sim_num(stats.min),
            sim_num(stats.max),
            sim_num(stats.mean),
            sim_num(stats.sum),
            sim_num(stats.std_dev),
        ],
        None => std::array::from_fn(|_| String::new()),
    }
}

fn sim_strings(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|field| field.to_string()).collect()
}

fn result_tables(run: &SimulationRun, page_name: &str, scenario: &str) -> Result<Vec<ResultTable>, String> {
    let results = run.results.as_ref().ok_or("the run has no results to export")?;
    let mut tables: Vec<ResultTable> = Vec::new();
    let (flows, end_events, stuck) = match results {
        SimulationResults::Validation(results) => (&results.flows, &results.end_events, &results.stuck),
        SimulationResults::Time(results) => (&results.flows, &results.end_events, &results.stuck),
        SimulationResults::Resources(results) | SimulationResults::Calendars(results) => {
            (&results.time.flows, &results.time.end_events, &results.time.stuck)
        }
    };
    match results {
        SimulationResults::Validation(results) => {
            tables.push(ResultTable {
                name: "Summary",
                header: sim_strings(&["Page", "Scenario", "Level", "Seed", "Trigger tokens", "Finished tokens", "Unfinished tokens", "All finished"]),
                rows: vec![vec![
                    page_name.to_string(),
                    scenario.to_string(),
                    "validation".to_string(),
                    run.seed.to_string(),
                    results.trigger_tokens.to_string(),
                    results.finished_tokens.to_string(),
                    results.unfinished_tokens.to_string(),
                    results.all_finished.to_string(),
                ]],
            });
            let rows = results
                .activities
                .iter()
                .map(|activity| {
                    vec![
                        activity.id.clone(),
                        activity.name.clone().unwrap_or_default(),
                        activity.kind.to_string(),
                        activity.tokens.to_string(),
                    ]
                })
                .collect();
            tables.push(ResultTable { name: "Activities", header: sim_strings(&["Activity", "Name", "Type", "Tokens"]), rows });
        }
        SimulationResults::Time(results) => push_time_tables(&mut tables, run, page_name, scenario, "time", results),
        results @ (SimulationResults::Resources(_) | SimulationResults::Calendars(_)) => {
            let (level, results) = match results {
                SimulationResults::Resources(results) => ("resources", results),
                SimulationResults::Calendars(results) => ("calendars", results),
                _ => unreachable!("only the resource and calendar results carry resources"),
            };
            push_time_tables(&mut tables, run, page_name, scenario, level, &results.time);
            let resource_header = sim_strings(&[
                "Resource",
                "Name",
                "Capacity",
                "Available",
                "Busy",
                "Idle",
                "Utilization",
                "Acquisitions",
                "Wait count",
                "Wait min",
                "Wait max",
                "Wait mean",
                "Wait sum",
                "Wait std dev",
                "Fixed cost",
                "Hourly cost",
                "Unit cost",
                "Total cost",
                "Bottleneck rank",
                "Activities",
                "Calendar",
            ]);
            let resource_rows = results
                .resources
                .iter()
                .map(|resource| {
                    let mut row = vec![
                        resource.id.clone(),
                        resource.name.clone(),
                        resource.capacity.to_string(),
                        sim_num(resource.available_time),
                        sim_num(resource.busy_time),
                        sim_num(resource.idle_time),
                        format!("{}%", sim_num(resource.utilization)),
                        resource.acquisitions.to_string(),
                    ];
                    row.extend(sim_stat_fields(resource.wait.as_ref()));
                    row.extend([
                        sim_num(resource.fixed_cost),
                        sim_num(resource.hourly_cost),
                        sim_num(resource.unit_cost),
                        sim_num(resource.total_cost),
                        resource.bottleneck_rank.map(|rank| rank.to_string()).unwrap_or_default(),
                        resource.activities.join("; "),
                        resource.calendar.clone().unwrap_or_default(),
                    ]);
                    row
                })
                .collect();
            tables.push(ResultTable { name: "Resources", header: resource_header, rows: resource_rows });
            tables.push(ResultTable {
                name: "Costs",
                header: sim_strings(&["Activity fixed", "Resource fixed", "Resource unit", "Total fixed", "Total unit", "Total"]),
                rows: vec![vec![
                    sim_num(results.costs.activity_fixed_cost),
                    sim_num(results.costs.resource_fixed_cost),
                    sim_num(results.costs.resource_unit_cost),
                    sim_num(results.costs.total_fixed_cost),
                    sim_num(results.costs.total_unit_cost),
                    sim_num(results.costs.total_cost),
                ]],
            });
        }
    }
    let flow_rows = flows
        .iter()
        .map(|flow| {
            vec![
                flow.id.clone(),
                flow.name.clone().unwrap_or_default(),
                flow.source.clone(),
                flow.target.clone(),
                flow.tokens.to_string(),
            ]
        })
        .collect();
    tables.push(ResultTable { name: "Sequence flows", header: sim_strings(&["Flow", "Name", "Source", "Target", "Tokens"]), rows: flow_rows });
    let end_rows = end_events
        .iter()
        .map(|end| vec![end.id.clone(), end.name.clone().unwrap_or_default(), end.tokens.to_string()])
        .collect();
    tables.push(ResultTable { name: "End events", header: sim_strings(&["End event", "Name", "Tokens"]), rows: end_rows });
    if !stuck.is_empty() {
        let rows = stuck
            .iter()
            .map(|item| {
                vec![
                    item.element.clone(),
                    item.name.clone().unwrap_or_default(),
                    item.tokens.to_string(),
                    item.reason.to_string(),
                ]
            })
            .collect();
        tables.push(ResultTable { name: "Unfinished tokens", header: sim_strings(&["Element", "Name", "Tokens", "Reason"]), rows });
    }
    let notes: Vec<&SimulationIssue> = run.issues.iter().filter(|issue| issue.severity != "error").collect();
    if !notes.is_empty() {
        let rows = notes
            .iter()
            .map(|note| {
                vec![
                    note.severity.to_string(),
                    note.rule.to_string(),
                    note.message.clone(),
                    note.shape.clone().unwrap_or_default(),
                ]
            })
            .collect();
        tables.push(ResultTable { name: "Notes", header: sim_strings(&["Severity", "Rule", "Message", "Shape"]), rows });
    }
    Ok(tables)
}

fn push_time_tables(tables: &mut Vec<ResultTable>, run: &SimulationRun, page_name: &str, scenario: &str, level: &str, results: &Level2Results) {
    let throughput = sim_stat_fields(results.throughput.as_ref());
    let summary = vec![
        page_name.to_string(),
        scenario.to_string(),
        level.to_string(),
        run.seed.to_string(),
        results.trigger_tokens.to_string(),
        results.finished_tokens.to_string(),
        results.unfinished_tokens.to_string(),
        results.all_finished.to_string(),
        throughput[0].clone(),
        throughput[1].clone(),
        throughput[2].clone(),
        throughput[3].clone(),
        throughput[4].clone(),
        results.makespan.map(sim_num).unwrap_or_default(),
        throughput[5].clone(),
        sim_num(results.total_wait),
    ];
    let summary_header = sim_strings(&[
        "Page",
        "Scenario",
        "Level",
        "Seed",
        "Trigger tokens",
        "Finished tokens",
        "Unfinished tokens",
        "All finished",
        "Throughput count",
        "Throughput min",
        "Throughput max",
        "Throughput mean",
        "Throughput sum",
        "Makespan",
        "Throughput std dev",
        "Total wait",
    ]);
    tables.push(ResultTable { name: "Summary", header: summary_header, rows: vec![summary] });
    let activity_header = sim_strings(&[
        "Activity",
        "Name",
        "Type",
        "Tokens",
        "Wait count",
        "Wait min",
        "Wait max",
        "Wait mean",
        "Wait sum",
        "Wait std dev",
        "Service count",
        "Service min",
        "Service max",
        "Service mean",
        "Service sum",
        "Service std dev",
        "Throughput count",
        "Throughput min",
        "Throughput max",
        "Throughput mean",
        "Throughput sum",
        "Throughput std dev",
    ]);
    let rows = results
        .activities
        .iter()
        .map(|activity| {
            let mut row = vec![activity.id.clone(), activity.name.clone().unwrap_or_default(), activity.kind.to_string(), activity.tokens.to_string()];
            row.extend(sim_stat_fields(activity.wait.as_ref()));
            row.extend(sim_stat_fields(activity.service.as_ref()));
            row.extend(sim_stat_fields(activity.throughput.as_ref()));
            row
        })
        .collect();
    tables.push(ResultTable { name: "Activities", header: activity_header, rows });
}

fn simulation_xlsx(sheets: &[(String, Vec<Vec<String>>)]) -> Result<Vec<u8>, String> {
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
    const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    if sheets.is_empty() || sheets.iter().any(|(name, _)| name.trim().is_empty() || name.chars().count() > 31) {
        return Err("the workbook needs at least one sheet with a short name".to_string());
    }
    let mut content_types = format!(
        "{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>"
    );
    let mut workbook_sheets = String::new();
    let mut workbook_rels = String::new();
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for (index, (name, rows)) in sheets.iter().enumerate() {
        let number = index + 1;
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{number}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        workbook_sheets.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{number}\" r:id=\"rId{number}\"/>",
            escape_html(&xml_text(name))
        ));
        workbook_rels.push_str(&format!(
            "<Relationship Id=\"rId{number}\" Type=\"{RELS}/worksheet\" Target=\"worksheets/sheet{number}.xml\"/>"
        ));
        let width = rows.first().map(Vec::len).unwrap_or(1).max(1).min(31);
        let mut sheet = format!(
            "{HEAD}<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><cols>"
        );
        for column in 0..width {
            sheet.push_str(&format!(
                "<col min=\"{}\" max=\"{}\" width=\"24\" customWidth=\"1\"/>",
                column + 1,
                column + 1
            ));
        }
        sheet.push_str("</cols><sheetData>");
        for (r, cells) in rows.iter().enumerate() {
            sheet.push_str(&format!("<row r=\"{}\">", r + 1));
            for (c, text) in cells.iter().enumerate() {
                let escaped = escape_html(&xml_text(text).chars().take(32_767).collect::<String>());
                sheet.push_str(&format!(
                    "<c r=\"{}{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    column_letters(c),
                    r + 1,
                    escaped
                ));
            }
            sheet.push_str("</row>");
        }
        sheet.push_str("</sheetData></worksheet>");
        parts.push((format!("xl/worksheets/sheet{number}.xml"), sheet.into_bytes()));
    }
    content_types.push_str("</Types>");
    let mut all: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".to_string(), content_types.into_bytes()),
        (
            "_rels/.rels".to_string(),
            format!(
                "{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{RELS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
            )
            .into_bytes(),
        ),
        (
            "xl/workbook.xml".to_string(),
            format!(
                "{HEAD}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{RELS}\"><sheets>{workbook_sheets}</sheets></workbook>"
            )
            .into_bytes(),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_string(),
            format!(
                "{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{workbook_rels}</Relationships>"
            )
            .into_bytes(),
        ),
    ];
    all.extend(parts);
    zip_parts(all.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())))
}

fn data_value<'a>(shape: &'a layoutcraft_model::Shape, name: &str) -> Option<&'a str> {
    shape.data.iter().find(|row| row.name == name).map(|row| row.value.as_str())
}

fn issue_error(rule: &'static str, shape: Option<String>, message: String) -> SimulationIssue {
    SimulationIssue { severity: "error", rule, message, shape }
}

fn issue_note(rule: &'static str, shape: Option<String>, message: String) -> SimulationIssue {
    SimulationIssue { severity: "note", rule, message, shape }
}

pub(crate) fn collect_elements(content: &FlowContent, nodes: &mut Vec<String>, flows: &mut Vec<String>) {
    for item in &content.items {
        match item {
            FlowItem::Node(node) => {
                nodes.push(node.id.clone());
                if let BpmnNodeKind::SubProcess(sub) = &node.kind {
                    collect_elements(&sub.content, nodes, flows);
                }
            }
            FlowItem::Flow(flow) => flows.push(flow.id.clone()),
            _ => {}
        }
    }
}

/// Parses one `SIM_Resource` option: a resource id or performer name with an optional quantity, written `Doctor`, `Doctor x2`,
/// `Doctor x 2`, `Doctor *2` or `Doctor*2`.
pub(crate) fn parse_resource_option(text: &str) -> Result<(String, u64), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("the resource option is empty".to_string());
    }
    let mut name = text.to_string();
    let mut quantity_text: Option<String> = None;
    if let Some((before, after)) = text.rsplit_once('*') {
        name = before.trim().to_string();
        quantity_text = Some(after.trim().to_string());
    } else {
        let parts: Vec<&str> = text.split_whitespace().collect();
        if parts.len() >= 2 {
            let last = parts[parts.len() - 1];
            if let Some(rest) = last.strip_prefix('x').or_else(|| last.strip_prefix('X')) {
                if !rest.is_empty() {
                    quantity_text = Some(rest.to_string());
                    name = parts[..parts.len() - 1].join(" ");
                }
            } else if parts.len() >= 3 && (parts[parts.len() - 2] == "x" || parts[parts.len() - 2] == "X") {
                quantity_text = Some(last.to_string());
                name = parts[..parts.len() - 2].join(" ");
            }
        }
    }
    let mut quantity = 1;
    if let Some(text) = quantity_text {
        quantity = text.parse::<u64>().map_err(|_| format!("the quantity \"{text}\" is not a whole number"))?;
        if quantity == 0 {
            return Err("the quantity must be at least 1".to_string());
        }
    }
    if name.is_empty() {
        return Err("the resource option has no name".to_string());
    }
    Ok((name, quantity))
}

fn sim_error_parts(error: &SimError) -> (&'static str, String, String) {
    let (rule, element) = match error {
        SimError::InvalidParameter { element, .. } => ("invalid-parameter", element.clone()),
        SimError::Unsupported { element, .. } => ("unsupported", element.clone()),
        SimError::InvalidModel { element, .. } => ("invalid-model", element.clone()),
        SimError::LimitReached { element, .. } | SimError::TimeLimitReached { element, .. } => ("limit", element.clone()),
        SimError::Cancelled => ("cancelled", String::new()),
    };
    (rule, element, error.to_string())
}

fn issue_error_text(error: &SimulationIssue) -> String {
    let shape = error.shape.as_deref().map(|shape| format!(" [shape {shape}]")).unwrap_or_default();
    format!("{}: {}{shape}", error.rule, error.message)
}

fn activity_name(runs: &[SimulationRun], id: &str) -> Option<String> {
    for run in runs {
        if let Some(SimulationResults::Time(results)) = &run.results {
            if let Some(activity) = results.activities.iter().find(|activity| activity.id == id) {
                return activity.name.clone();
            }
        }
        if let Some(SimulationResults::Resources(results) | SimulationResults::Calendars(results)) = &run.results {
            if let Some(activity) = results.time.activities.iter().find(|activity| activity.id == id) {
                return activity.name.clone();
            }
        }
    }
    None
}

fn resource_name(runs: &[SimulationRun], id: &str) -> Option<String> {
    for run in runs {
        if let Some(SimulationResults::Resources(results) | SimulationResults::Calendars(results)) = &run.results {
            if let Some(resource) = results.resources.iter().find(|resource| resource.id == id) {
                return Some(resource.name.clone());
            }
        }
    }
    None
}

fn comparison_cells(left: &SimulationReplications, right: &SimulationReplications) -> Vec<ComparisonCell> {
    let Some(left_aggregate) = left.aggregate.as_ref() else { return Vec::new() };
    let Some(right_aggregate) = right.aggregate.as_ref() else { return Vec::new() };
    let mut cells: Vec<ComparisonCell> = Vec::new();
    let mut push = |section: ComparisonSection, element: Option<String>, name: Option<String>, metric: &str, left: Option<f64>, right: Option<f64>| {
        let changed = left != right;
        cells.push(ComparisonCell { section, element, name, metric: metric.to_string(), left, right, changed });
    };
    push(ComparisonSection::Summary, None, None, "finishedTokens", Some(left_aggregate.finished_tokens.mean), Some(right_aggregate.finished_tokens.mean));
    push(ComparisonSection::Summary, None, None, "unfinishedTokens", Some(left_aggregate.unfinished_tokens.mean), Some(right_aggregate.unfinished_tokens.mean));
    for (metric, left_value, right_value) in [
        ("makespanMean", left_aggregate.makespan.as_ref().map(|stats| stats.mean), right_aggregate.makespan.as_ref().map(|stats| stats.mean)),
        (
            "throughputMean",
            left_aggregate.throughput_mean.as_ref().map(|stats| stats.mean),
            right_aggregate.throughput_mean.as_ref().map(|stats| stats.mean),
        ),
        ("totalWaitMean", left_aggregate.total_wait.as_ref().map(|stats| stats.mean), right_aggregate.total_wait.as_ref().map(|stats| stats.mean)),
        ("totalCostMean", left_aggregate.total_cost.as_ref().map(|stats| stats.mean), right_aggregate.total_cost.as_ref().map(|stats| stats.mean)),
    ] {
        if left_value.is_some() || right_value.is_some() {
            push(ComparisonSection::Summary, None, None, metric, left_value, right_value);
        }
    }
    let mut activity_ids: std::collections::BTreeSet<String> = left_aggregate.activities.keys().cloned().collect();
    activity_ids.extend(right_aggregate.activities.keys().cloned());
    for id in activity_ids {
        let left_stats = left_aggregate.activities.get(&id);
        let right_stats = right_aggregate.activities.get(&id);
        let name = activity_name(&left.runs, &id).or_else(|| activity_name(&right.runs, &id));
        for (metric, left_value, right_value) in [
            (
                "waitMean",
                left_stats.and_then(|stats| stats.wait_mean.as_ref()).map(|stats| stats.mean),
                right_stats.and_then(|stats| stats.wait_mean.as_ref()).map(|stats| stats.mean),
            ),
            (
                "serviceMean",
                left_stats.and_then(|stats| stats.service_mean.as_ref()).map(|stats| stats.mean),
                right_stats.and_then(|stats| stats.service_mean.as_ref()).map(|stats| stats.mean),
            ),
            (
                "throughputMean",
                left_stats.and_then(|stats| stats.throughput_mean.as_ref()).map(|stats| stats.mean),
                right_stats.and_then(|stats| stats.throughput_mean.as_ref()).map(|stats| stats.mean),
            ),
        ] {
            if left_value.is_some() || right_value.is_some() {
                push(ComparisonSection::Activity, Some(id.clone()), name.clone(), metric, left_value, right_value);
            }
        }
    }
    let mut resource_ids: std::collections::BTreeSet<String> = left_aggregate.resources.keys().cloned().collect();
    resource_ids.extend(right_aggregate.resources.keys().cloned());
    for id in resource_ids {
        let left_stats = left_aggregate.resources.get(&id);
        let right_stats = right_aggregate.resources.get(&id);
        let name = resource_name(&left.runs, &id).or_else(|| resource_name(&right.runs, &id));
        for (metric, left_value, right_value) in [
            ("availableTimeMean", left_stats.map(|stats| stats.available_time.mean), right_stats.map(|stats| stats.available_time.mean)),
            ("busyTimeMean", left_stats.map(|stats| stats.busy_time.mean), right_stats.map(|stats| stats.busy_time.mean)),
            ("utilizationMean", left_stats.map(|stats| stats.utilization.mean), right_stats.map(|stats| stats.utilization.mean)),
            ("totalCostMean", left_stats.map(|stats| stats.total_cost.mean), right_stats.map(|stats| stats.total_cost.mean)),
        ] {
            if left_value.is_some() || right_value.is_some() {
                push(ComparisonSection::Resource, Some(id.clone()), name.clone(), metric, left_value, right_value);
            }
        }
    }
    cells
}

fn scenario_level(text: &str) -> Option<SimulationLevel> {
    match text {
        "validation" => Some(SimulationLevel::Validation),
        "time" => Some(SimulationLevel::Time),
        "resources" => Some(SimulationLevel::Resources),
        "calendars" => Some(SimulationLevel::Calendars),
        _ => None,
    }
}

impl Engine {
    /// Simulate one named scenario once (`scenario` by id or name): its Shape Data overrides replace or add the page's rows, its level
    /// and seed apply when set, and the drawing is not changed. Replications are not run here; see `simulate_scenario`.
    pub fn simulate_page_scenario(&self, page: usize, scenario: &str, options: &SimulationOptions) -> Result<SimulationRun, String> {
        let def = self.bpmn_scenario(scenario)?;
        let mut effective = options.clone();
        if let Some(level) = def.level.as_deref().and_then(scenario_level) {
            effective.level = level;
        }
        if let Some(seed) = def.seed {
            effective.seed = seed;
        }
        self.simulate_page_inner(page, &effective, Some(&def.overrides), None)
    }

    /// `simulate_page_scenario` with a progress/cancel callback: `control` is called while the run is in progress and returning false
    /// stops it with a `cancelled` finding (no results); see `Engine::simulate_page_with_control`.
    pub fn simulate_page_scenario_with_control(
        &self,
        page: usize,
        scenario: &str,
        options: &SimulationOptions,
        control: &mut dyn FnMut(SimulationProgress) -> bool,
    ) -> Result<SimulationRun, String> {
        let def = self.bpmn_scenario(scenario)?;
        let mut effective = options.clone();
        if let Some(level) = def.level.as_deref().and_then(scenario_level) {
            effective.level = level;
        }
        if let Some(seed) = def.seed {
            effective.seed = seed;
        }
        self.simulate_page_inner(page, &effective, Some(&def.overrides), Some(control))
    }

    /// Simulate a named scenario with replications: effective replications are `replications` when given, else the scenario's count,
    /// else 1; run `i` uses seed `base_seed + i` for `i = 0..count`. Returns the runs and their aggregate (None if any run had an error
    /// finding). The drawing is not changed.
    pub fn simulate_scenario(
        &self,
        page: usize,
        scenario: &str,
        options: &SimulationOptions,
        replications: Option<u64>,
    ) -> Result<SimulationReplications, String> {
        let def = self.bpmn_scenario(scenario)?;
        let mut effective = options.clone();
        if let Some(level) = def.level.as_deref().and_then(scenario_level) {
            effective.level = level;
        }
        if let Some(seed) = def.seed {
            effective.seed = seed;
        }
        let count = replications.or(def.replications).unwrap_or(1);
        if count == 0 || count > 10_000 {
            return Err("replications must be a whole number from 1 to 10000".to_string());
        }
        let base_seed = effective.seed;
        let mut runs = Vec::new();
        for index in 0..count {
            let mut opts = effective.clone();
            opts.seed = base_seed.wrapping_add(index);
            runs.push(self.simulate_page_inner(page, &opts, Some(&def.overrides), None)?);
        }
        let aggregate = aggregate_replications(&runs);
        Ok(SimulationReplications { level: effective.level, seed: base_seed, replications: count, scenario: Some(def.name), runs, aggregate })
    }

    /// Simulate the page without a scenario for `replications` runs (`seed, seed + 1, ...`) and return the runs and their aggregate.
    pub fn simulate_page_replications(&self, page: usize, options: &SimulationOptions, replications: u64) -> Result<SimulationReplications, String> {
        if replications == 0 || replications > 10_000 {
            return Err("replications must be a whole number from 1 to 10000".to_string());
        }
        let base_seed = options.seed;
        let mut runs = Vec::new();
        for index in 0..replications {
            let mut opts = options.clone();
            opts.seed = base_seed.wrapping_add(index);
            runs.push(self.simulate_page_inner(page, &opts, None, None)?);
        }
        let aggregate = aggregate_replications(&runs);
        Ok(SimulationReplications { level: options.level, seed: base_seed, replications, scenario: None, runs, aggregate })
    }

    /// Compare two scenarios side by side (either may be None for the base drawing): each side runs with its effective level, seed and
    /// replications (explicit `replications` overrides both when given), and the result lists the summary, activity and resource cells
    /// with left/right values and whether they differ. Error findings in either side are returned as an `Err` naming the side.
    pub fn compare_scenarios(
        &self,
        page: usize,
        left: Option<&str>,
        right: Option<&str>,
        options: &SimulationOptions,
        replications: Option<u64>,
    ) -> Result<ScenarioComparison, String> {
        let left_run = self
            .comparison_side(page, left, options, replications)
            .map_err(|error| format!("The left scenario: {error}"))?;
        if let Some(error) = left_run.error() {
            return Err(format!("The left scenario: {}", issue_error_text(error)));
        }
        if left_run.aggregate.is_none() {
            return Err("The left scenario: the run has no aggregate results.".to_string());
        }
        let right_run = self
            .comparison_side(page, right, options, replications)
            .map_err(|error| format!("The right scenario: {error}"))?;
        if let Some(error) = right_run.error() {
            return Err(format!("The right scenario: {}", issue_error_text(error)));
        }
        if right_run.aggregate.is_none() {
            return Err("The right scenario: the run has no aggregate results.".to_string());
        }
        let left_side = ComparisonSide {
            scenario: left_run.scenario.clone(),
            level: left_run.level,
            seed: left_run.seed,
            replications: left_run.replications,
        };
        let right_side = ComparisonSide {
            scenario: right_run.scenario.clone(),
            level: right_run.level,
            seed: right_run.seed,
            replications: right_run.replications,
        };
        let cells = comparison_cells(&left_run, &right_run);
        Ok(ScenarioComparison { left: left_side, right: right_side, cells })
    }

    fn comparison_side(
        &self,
        page: usize,
        scenario: Option<&str>,
        options: &SimulationOptions,
        replications: Option<u64>,
    ) -> Result<SimulationReplications, String> {
        match scenario {
            Some(key) => self.simulate_scenario(page, key, options, replications),
            None => self.simulate_page_replications(page, options, replications.unwrap_or(1)),
        }
    }

    /// Simulate the BPMN processes drawn on `page` (docs/79-simulation.md): Level 1 process validation, Level 2 time analysis, Level 3
    /// resource analysis or Level 4 calendar analysis.
    ///
    /// The page is read as the BPMN model `export_bpmn` writes, so a drawing made with the BPMN stencil simulates without a file on disk. All
    /// page processes with content are simulated together. The parameters are read from the `SIM_*` Shape Data rows of the BPMN elements:
    /// `SIM_TriggerCount` on start events, `SIM_Probability` on sequence flows out of exclusive, inclusive or event-based gateways,
    /// `SIM_LoopCount` on standard-loop activities, for Time/Resource/Calendar analysis `SIM_Duration` on timed activities, catching events
    /// and timer boundary events and `SIM_InterArrival` on start events, and for Resource/Calendar analysis `SIM_Resource` (or
    /// `BPMN_Performers`) with resource definitions (and for Level 4 the optional weekly `calendar`) from the Performers metadata.
    /// `SIM_Resource` lists requirement groups separated by `;` (all required together), each with alternatives separated by `|` and an
    /// optional quantity written `Name x2`, `Name x 2` or `Name*2`. The drawing is not changed. A reading or simulation error is returned
    /// in `issues` with the shape or connector it is about and `results` is then None; only a missing document or page is an `Err`.
    pub fn simulate_page(&self, page: usize, options: &SimulationOptions) -> Result<SimulationRun, String> {
        self.simulate_page_inner(page, options, None, None)
    }

    /// `simulate_page` with a progress/cancel callback: `control` is called as the run advances (tokens/events processed, simulated
    /// time, tokens created and finished) and returning false stops the run: the result has no results and an error finding with rule
    /// `cancelled` (`SimulationRun::cancelled`). The drawing is not changed.
    pub fn simulate_page_with_control(
        &self,
        page: usize,
        options: &SimulationOptions,
        control: &mut dyn FnMut(SimulationProgress) -> bool,
    ) -> Result<SimulationRun, String> {
        self.simulate_page_inner(page, options, None, Some(control))
    }

    fn simulate_page_inner(
        &self,
        page: usize,
        options: &SimulationOptions,
        overrides: Option<&BTreeMap<String, BTreeMap<String, String>>>,
        control: Option<&mut dyn FnMut(SimulationProgress) -> bool>,
    ) -> Result<SimulationRun, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let mut issues: Vec<SimulationIssue> = Vec::new();
        let exported = match self.export_bpmn(page) {
            Ok(exported) => exported,
            Err(message) if message.contains("no shapes of the BPMN stencil") => {
                issues.push(issue_error(
                    "no-process",
                    None,
                    "This page has no BPMN process to simulate: it has no shapes of the BPMN stencil. Draw the process with the BPMN stencil and give it a start event and an end event."
                        .to_string(),
                ));
                return Ok(SimulationRun { level: options.level, seed: options.seed, results: None, issues });
            }
            Err(message) => return Err(message),
        };
        let (defs, _) = layoutcraft_bpmn::read(exported.text.as_bytes()).map_err(|error| error.to_string())?;
        issues.extend(exported.notes.iter().map(|note| issue_note("export", None, note.clone())));

        let processes: Vec<&Process> =
            defs.processes().filter(|process| process.content.nodes().next().is_some() || process.content.flows().next().is_some()).collect();
        if processes.is_empty() {
            issues.push(issue_error(
                "no-process",
                None,
                "This page has no BPMN process to simulate. Draw the process with the BPMN stencil and give it a start event and an end event."
                    .to_string(),
            ));
            return Ok(SimulationRun { level: options.level, seed: options.seed, results: None, issues });
        }
        let message_flows: Vec<&MessageFlow> = defs.collaborations().flat_map(|collaboration| &collaboration.message_flows).collect();
        let simulated_processes: Vec<&Process> = processes.clone();
        if simulated_processes.len() > 1 {
            issues.push(issue_note(
                "process-chosen",
                None,
                format!(
                    "The page has {} processes{}; all were simulated together.",
                    simulated_processes.len(),
                    if message_flows.is_empty() { String::new() } else { format!(" and {} message flows", message_flows.len()) }
                ),
            ));
        }

        // The Shape Data rows of connectors are not in the model: read them from their sheets once.
        let mut connector_rows: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut connector_ids: HashSet<String> = HashSet::new();
        for connector in &page_data.connectors {
            if let Some(id) = &connector.visio_id {
                connector_ids.insert(id.clone());
                connector_rows.insert(id.clone(), self.shape_data(page, id));
            }
        }
        let connector_by_bpmn: HashMap<String, String> =
            connector_rows.iter().filter_map(|(id, rows)| Some((rows.get("BPMN_Id")?.clone(), id.clone()))).collect();
        let shape_of = |element: &str| -> Option<String> {
            if let Some(shape) =
                page_data.shapes.iter().find(|shape| data_value(shape, "BPMN_Id") == Some(element) && data_value(shape, "BPMN_LabelOf").is_none())
            {
                return shape.visio_id.clone();
            }
            if let Some(id) = connector_by_bpmn.get(element) {
                return Some(id.clone());
            }
            let visio = element.strip_prefix("Shape_").or_else(|| element.strip_prefix("Flow_"))?;
            let on_shapes = page_data.shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(visio));
            (on_shapes || connector_ids.contains(visio)).then(|| visio.to_string())
        };
        let rows_of = |shape_id: &str| -> HashMap<String, String> {
            if connector_ids.contains(shape_id) {
                return connector_rows.get(shape_id).cloned().unwrap_or_default();
            }
            page_data
                .shapes
                .iter()
                .find(|shape| shape.visio_id.as_deref() == Some(shape_id))
                .map(|shape| shape.data.iter().map(|row| (row.name.clone(), row.value.clone())).collect())
                .unwrap_or_default()
        };

        let mut node_ids = Vec::new();
        let mut flow_ids = Vec::new();
        for selected in &simulated_processes {
            collect_elements(&selected.content, &mut node_ids, &mut flow_ids);
        }
        let level2 = matches!(options.level, SimulationLevel::Time | SimulationLevel::Resources | SimulationLevel::Calendars);
        let resources_level = matches!(options.level, SimulationLevel::Resources | SimulationLevel::Calendars);
        let calendars_level = options.level == SimulationLevel::Calendars;
        let mut parameters = Parameters::new();
        let mut parse_errors: Vec<SimulationIssue> = Vec::new();
        let mut resource_by_name: HashMap<String, String> = HashMap::new();
        if resources_level {
            let meta = self.bpmn_meta();
            let default_calendar = meta.default_calendar.as_ref().and_then(|id| meta.calendars.iter().find(|calendar| &calendar.id == id));
            for definition in &meta.performers {
                parameters.set_resource_details(
                    definition.id.clone(),
                    definition.name.clone(),
                    definition.resource_count.unwrap_or(1),
                    definition.resource_fixed_cost.unwrap_or(0.0),
                    definition.resource_hourly_cost.unwrap_or(0.0),
                );
                if calendars_level {
                    let explicit = definition.calendar.as_deref().map(str::trim).filter(|text| !text.is_empty());
                    let (text, inline) = match explicit {
                        Some(reference) => match meta
                            .calendars
                            .iter()
                            .find(|calendar| calendar.id == reference || calendar.name.eq_ignore_ascii_case(reference))
                        {
                            Some(calendar) => (Some(calendar.availability.clone()), false),
                            None => (Some(reference.to_string()), true),
                        },
                        None => (default_calendar.map(|calendar| calendar.availability.clone()), false),
                    };
                    if let Some(text) = text {
                        match layoutcraft_sim::Calendar::parse(&text) {
                            Ok(calendar) => parameters.set_resource_calendar(definition.id.clone(), calendar),
                            Err(error) => parse_errors.push(issue_error(
                                "invalid-parameter",
                                None,
                                if inline {
                                    format!(
                                        "The calendar \"{text}\" of resource \"{}\" is neither a defined calendar nor valid availability: {error}.",
                                        definition.name
                                    )
                                } else {
                                    format!("The calendar \"{text}\" of resource \"{}\" is not valid: {error}.", definition.name)
                                },
                            )),
                        }
                    }
                }
                resource_by_name.insert(definition.name.trim().to_ascii_lowercase(), definition.id.clone());
            }
        }
        for id in node_ids.iter().chain(flow_ids.iter()) {
            let Some(shape_id) = shape_of(id) else {
                continue;
            };
            let mut rows = rows_of(&shape_id);
            if let Some(overrides) = overrides {
                if let Some(element_rows) = overrides.get(id) {
                    for (name, value) in element_rows {
                        rows.insert(name.clone(), value.clone());
                    }
                }
            }
            let sim_resource_present = rows.get("SIM_Resource").is_some_and(|value| !value.trim().is_empty());
            for (name, value) in &rows {
                if !name.starts_with("SIM_") {
                    continue;
                }
                match name.as_str() {
                    "SIM_TriggerCount" => match value.trim().parse::<u64>() {
                        Ok(count) => parameters.set_trigger_count(id.clone(), count),
                        Err(_) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The trigger count \"{value}\" is not a whole number."),
                        )),
                    },
                    "SIM_Probability" => match value.trim().parse::<f64>() {
                        Ok(percent) => parameters.set_probability(id.clone(), percent),
                        Err(_) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The probability \"{value}\" is not a number from 0 to 100."),
                        )),
                    },
                    "SIM_Duration" if level2 => match Distribution::parse(&value) {
                        Ok(duration) => parameters.set_duration(id.clone(), duration),
                        Err(error) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The duration \"{value}\" is not valid: {error}"),
                        )),
                    },
                    "SIM_InterArrival" if level2 => match Distribution::parse(&value) {
                        Ok(interval) => parameters.set_inter_arrival(id.clone(), interval),
                        Err(error) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The inter-arrival \"{value}\" is not valid: {error}"),
                        )),
                    },
                    "SIM_LoopCount" => match value.trim().parse::<u64>() {
                        Ok(count) => parameters.set_loop_count(id.clone(), count),
                        Err(_) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The loop count \"{value}\" is not a whole number."),
                        )),
                    },
                    "SIM_Resource" if resources_level => {
                        let mut groups: Vec<Vec<ResourceNeed>> = Vec::new();
                        let mut had_error = false;
                        for group_text in value.split(';').map(str::trim).filter(|part| !part.is_empty()) {
                            let mut group: Vec<ResourceNeed> = Vec::new();
                            for option_text in group_text.split('|').map(str::trim).filter(|part| !part.is_empty()) {
                                match parse_resource_option(option_text) {
                                    Ok((name, quantity)) => {
                                        let found = if parameters.resources.contains_key(&name) {
                                            Some(name.clone())
                                        } else {
                                            resource_by_name.get(&name.to_ascii_lowercase()).cloned()
                                        };
                                        match found {
                                            Some(resource) => group.push(ResourceNeed { resource, quantity }),
                                            None => {
                                                had_error = true;
                                                parse_errors.push(issue_error(
                                                    "invalid-parameter",
                                                    Some(shape_id.clone()),
                                                    format!("The resource \"{name}\" is not defined in the Performers definitions."),
                                                ));
                                            }
                                        }
                                    }
                                    Err(message) => {
                                        had_error = true;
                                        parse_errors.push(issue_error(
                                            "invalid-parameter",
                                            Some(shape_id.clone()),
                                            format!("The resource option \"{option_text}\" is not valid: {message}."),
                                        ));
                                    }
                                }
                            }
                            if !group.is_empty() {
                                groups.push(group);
                            }
                        }
                        if !groups.is_empty() && !had_error {
                            parameters.set_resource_groups(id.clone(), groups);
                        }
                    }
                    "SIM_ActivityCost" if resources_level => match value.trim().parse::<f64>() {
                        Ok(cost) => parameters.set_activity_fixed_cost(id.clone(), cost),
                        Err(_) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The activity fixed cost \"{value}\" is not a number."),
                        )),
                    },
                    "SIM_StartDate" if calendars_level => match layoutcraft_sim::SimulationStart::parse(value.trim()) {
                        Ok(start) => match parameters.simulation_start {
                            Some(existing) if existing != start => parse_errors.push(issue_error(
                                "invalid-parameter",
                                Some(shape_id.clone()),
                                "The start date is given more than once with different values.".to_string(),
                            )),
                            _ => parameters.set_simulation_start(start),
                        },
                        Err(error) => parse_errors.push(issue_error(
                            "invalid-parameter",
                            Some(shape_id.clone()),
                            format!("The start date \"{value}\" is not valid: {error}."),
                        )),
                    },
                    "SIM_StartDate" => issues.push(issue_note(
                        "unused-parameter",
                        Some(shape_id.clone()),
                        "The row SIM_StartDate is used by Calendar analysis (Level 4) only; this run did not use it.".to_string(),
                    )),
                    "SIM_Duration" | "SIM_InterArrival" => issues.push(issue_note(
                        "unused-parameter",
                        Some(shape_id.clone()),
                        format!("The row {name} is used by Time analysis (Level 2) and later only; this Validation run did not use it."),
                    )),
                    "SIM_Resource" | "SIM_ActivityCost" => issues.push(issue_note(
                        "unused-parameter",
                        Some(shape_id.clone()),
                        format!("The row {name} is used by Resource and calendar analysis (Levels 3 and 4) only; this run did not use it."),
                    )),
                    _ => {
                        debug_assert!(!KNOWN_ROWS.contains(&name.as_str()));
                        issues.push(issue_note(
                            "unused-parameter",
                            Some(shape_id.clone()),
                            format!("The row {name} is not a simulation parameter of this version; it was ignored."),
                        ));
                    }
                }
            }
            if resources_level && !sim_resource_present {
                if let Some(performers) = rows.get("BPMN_Performers") {
                    let mut resolved: Vec<String> = Vec::new();
                    for part in performers.split(';').map(str::trim).filter(|part| !part.is_empty()) {
                        if parameters.resources.contains_key(part) {
                            if !resolved.iter().any(|known| known == part) {
                                resolved.push(part.to_string());
                            }
                        } else {
                            parse_errors.push(issue_error(
                                "invalid-parameter",
                                Some(shape_id.clone()),
                                format!("The assigned performer \"{part}\" is not a defined resource."),
                            ));
                        }
                    }
                    if !resolved.is_empty() {
                        parameters.set_resource_requirement(id.clone(), resolved);
                    }
                }
            }
        }
        if resources_level && parameters.resources.is_empty() {
            parse_errors.push(issue_error(
                "invalid-parameter",
                None,
                if calendars_level {
                    "Calendar analysis (Level 4) needs at least one resource definition; define a performer (resource) first.".to_string()
                } else {
                    "Resource analysis (Level 3) needs at least one resource definition; define a performer (resource) first.".to_string()
                },
            ));
        }
        if !parse_errors.is_empty() {
            issues.extend(parse_errors);
            return Ok(SimulationRun { level: options.level, seed: options.seed, results: None, issues });
        }

        let mut always = |_: SimulationProgress| true;
        let control: &mut dyn FnMut(SimulationProgress) -> bool = match control {
            Some(control) => control,
            None => &mut always,
        };
        let outcome: Result<SimulationResults, SimError> = match options.level {
            SimulationLevel::Validation => layoutcraft_sim::simulate_level1_processes_with_control(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level1Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens },
                &mut *control,
            )
            .map(SimulationResults::Validation),
            SimulationLevel::Time => layoutcraft_sim::simulate_level2_processes_with_control(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
                &mut *control,
            )
            .map(SimulationResults::Time),
            SimulationLevel::Resources => layoutcraft_sim::simulate_level3_processes_with_control(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
                &mut *control,
            )
            .map(SimulationResults::Resources),
            SimulationLevel::Calendars => layoutcraft_sim::simulate_level4_processes_with_control(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
                &mut *control,
            )
            .map(SimulationResults::Calendars),
        };
        match outcome {
            Ok(results) => {
                let notes = match &results {
                    SimulationResults::Validation(results) => results.notes.clone(),
                    SimulationResults::Time(results) => results.notes.clone(),
                    SimulationResults::Resources(results) | SimulationResults::Calendars(results) => results.time.notes.clone(),
                };
                for note in notes {
                    issues.push(issue_note("simulation-note", shape_of(&note.element), note.message));
                }
                Ok(SimulationRun { level: options.level, seed: options.seed, results: Some(results), issues })
            }
            Err(error) => {
                let (rule, element, message) = sim_error_parts(&error);
                issues.push(issue_error(rule, shape_of(&element), message));
                Ok(SimulationRun { level: options.level, seed: options.seed, results: None, issues })
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_shapes_lists_each_error_shape_once_and_skips_notes_and_global_errors() {
        let run = SimulationRun {
            level: SimulationLevel::Validation,
            seed: 1,
            results: None,
            issues: vec![
                issue_error("invalid-parameter", Some("shape_a".to_string()), "missing".to_string()),
                issue_note("unused-parameter", Some("shape_b".to_string()), "not used".to_string()),
                issue_error("invalid-parameter", None, "global".to_string()),
                issue_error("invalid-model", Some("shape_a".to_string()), "twice".to_string()),
                issue_error("unsupported", Some("connector_c".to_string()), "unsupported".to_string()),
            ],
        };
        assert_eq!(run.error_shapes(), vec!["shape_a".to_string(), "connector_c".to_string()]);
    }
}
