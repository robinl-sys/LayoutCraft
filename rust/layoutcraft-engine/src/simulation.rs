//! Process simulation on the shown page (docs/79-simulation.md): the engine glue for `layoutcraft-sim`.
//!
//! The page is read as the BPMN model `export_bpmn` writes; the simulation parameters come from the `SIM_*` Shape Data rows of the drawn
//! elements (shapes and connectors). Every finding names the shape or connector it is about, so a host can select it; a reading or
//! simulation error leaves `results` empty and a note that is not an error never does. Nothing here changes the drawing.
use std::collections::{HashMap, HashSet};

use layoutcraft_bpmn::model::{FlowContent, FlowItem, MessageFlow, NodeKind as BpmnNodeKind, Process};
use layoutcraft_sim::{CostSummary, Distribution, Error as SimError, Level1Options, Level2Options, Parameters, ResourceNeed};
use serde_json::{json, Value};

pub use layoutcraft_sim::{
    ActivityResult, ActivityTimeResult, EndEventResult, FlowResult, Level1Results, Level2Results, Level3Results, ResourceResult, Stats, Stuck,
};

use crate::Engine;

const KNOWN_ROWS: [&str; 8] = [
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

    pub fn level_name(&self) -> &'static str {
        match self.level {
            SimulationLevel::Validation => "validation",
            SimulationLevel::Time => "time",
            SimulationLevel::Resources => "resources",
            SimulationLevel::Calendars => "calendars",
        }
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

fn collect_elements(content: &FlowContent, nodes: &mut Vec<String>, flows: &mut Vec<String>) {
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
fn parse_resource_option(text: &str) -> Result<(String, u64), String> {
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
        SimError::InvalidParameter { element, .. } => ("invalid-parameter", element),
        SimError::Unsupported { element, .. } => ("unsupported", element),
        SimError::InvalidModel { element, .. } => ("invalid-model", element),
        SimError::LimitReached { element, .. } | SimError::TimeLimitReached { element, .. } => ("limit", element),
    };
    (rule, element.clone(), error.to_string())
}

impl Engine {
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
            let rows = rows_of(&shape_id);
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

        let outcome: Result<SimulationResults, SimError> = match options.level {
            SimulationLevel::Validation => layoutcraft_sim::simulate_level1_processes(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level1Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens },
            )
            .map(SimulationResults::Validation),
            SimulationLevel::Time => layoutcraft_sim::simulate_level2_processes(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
            )
            .map(SimulationResults::Time),
            SimulationLevel::Resources => layoutcraft_sim::simulate_level3_processes(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
            )
            .map(SimulationResults::Resources),
            SimulationLevel::Calendars => layoutcraft_sim::simulate_level4_processes(
                &simulated_processes,
                &message_flows,
                &parameters,
                &Level2Options { seed: options.seed, max_steps: options.max_steps, max_tokens: options.max_tokens, max_time: options.max_time },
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
