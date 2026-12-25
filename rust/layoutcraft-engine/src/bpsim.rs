//! BPSim 1.0 and 2.0 XML read/write for the simulation parameters LayoutCraft supports (docs/108-simulation-bpsim.md, SIM-42 first slice).
//!
//! The BPSim schemas are published by the Business Process Simulation Working Group (CC BY 3.0); this module is our own reader and writer
//! for a documented subset of `BPSimData`, not a BPSim implementation and not a conformance claim. It never changes the drawing unless
//! a host applies the returned rows on import.
use std::collections::{BTreeMap, HashMap};

use layoutcraft_bpmn::model::FlowContent;
use layoutcraft_bpmn::xml::{self, Element};
use layoutcraft_sim::Distribution;
use serde_json::json;

use crate::bpmn::escape_html;
use crate::bpmn_calendars::{CalendarDef, MAX_CALENDAR_DESCRIPTION, MAX_CALENDAR_NAME};
use crate::bpmn_docs::BpmnMeta;
use crate::bpmn_performers::{PerformerDef, PerformerKind, MAX_PERFORMER_NAME};
use crate::bpmn_scenarios::{ScenarioDef, MAX_SCENARIO_DESCRIPTION, MAX_SCENARIO_NAME};
use crate::Engine;

pub const BPSIM_1_NAMESPACE: &str = "http://www.bpsim.org/schemas/1.0";
pub const BPSIM_2_NAMESPACE: &str = "http://www.bpsim.org/schemas/2.0";

/// Which BPSim XML schema namespace a document uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BpsimVersion {
    V1,
    V2,
}

impl BpsimVersion {
    pub fn namespace(self) -> &'static str {
        match self {
            BpsimVersion::V1 => BPSIM_1_NAMESPACE,
            BpsimVersion::V2 => BPSIM_2_NAMESPACE,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BpsimVersion::V1 => "BPSim 1.0",
            BpsimVersion::V2 => "BPSim 2.0",
        }
    }

    pub fn from_namespace(namespace: &str) -> Option<Self> {
        match namespace {
            BPSIM_1_NAMESPACE => Some(BpsimVersion::V1),
            BPSIM_2_NAMESPACE => Some(BpsimVersion::V2),
            _ => None,
        }
    }
}

/// What `Engine::export_bpsim` wrote: the XML text, its version and what could not be written.
#[derive(Clone, Debug, PartialEq)]
pub struct BpsimExport {
    pub version: BpsimVersion,
    pub xml: String,
    pub notes: Vec<String>,
}

/// One BPSim Scenario `Calendar` read from the document: its name and LayoutCraft availability text (from the iCalendar
/// `X-LAYOUTCRAFT-AVAILABILITY` property or a valid availability `DESCRIPTION`).
#[derive(Clone, Debug, PartialEq)]
pub struct BpsimCalendar {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub availability: String,
}

/// LayoutCraft resource settings read from a BPSim resource ElementParameters: capacity (`quantity`), fixed cost and per-hour cost.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BpsimResource {
    pub count: Option<u64>,
    pub fixed_cost: Option<f64>,
    pub hourly_cost: Option<f64>,
}

/// One BPSim Scenario read from a document, with the LayoutCraft simulation rows its ElementParameters mapped to.
#[derive(Clone, Debug, PartialEq)]
pub struct BpsimScenario {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// BPSim Scenario `seed` when it is a non-negative whole number.
    pub seed: Option<u64>,
    /// BPSim Scenario `replication` when it is from 1 to 10000.
    pub replications: Option<u64>,
    /// BPMN element id -> mapped `SIM_*` rows (text values), in element and row order.
    pub rows: BTreeMap<String, Vec<(String, String)>>,
    /// Performer/resource name or id -> resource capacity and cost settings mapped from resource ElementParameters.
    pub resources: BTreeMap<String, BpsimResource>,
    /// Named calendar definitions read from Scenario Calendar elements (LayoutCraft availability text).
    pub calendars: Vec<BpsimCalendar>,
    /// Scenario attributes, parameters and values that are not mapped in this slice.
    pub notes: Vec<String>,
}

/// A parsed BPSim 1.0 or 2.0 `BPSimData` document.
#[derive(Clone, Debug, PartialEq)]
pub struct BpsimDocument {
    pub version: BpsimVersion,
    pub scenarios: Vec<BpsimScenario>,
}

fn note(notes: &mut Vec<String>, text: String) {
    if !notes.iter().any(|known| known == &text) {
        notes.push(text);
    }
}

fn clean_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() {
        "0".to_string()
    } else {
        text.to_string()
    }
}

fn time_unit_factor(unit: &str) -> Option<f64> {
    match unit.trim() {
        "ms" => Some(1.0 / 60_000.0),
        "s" => Some(1.0 / 60.0),
        "min" => Some(1.0),
        "hour" => Some(60.0),
        "day" => Some(1_440.0),
        "year" => Some(525_600.0),
        _ => None,
    }
}

fn distribution_text(distribution: &Distribution) -> String {
    match *distribution {
        Distribution::Constant(value) => clean_number(value),
        Distribution::Uniform { min, max } => format!("uniform({}, {})", clean_number(min), clean_number(max)),
        Distribution::Normal { mean, std_dev } => format!("normal({}, {})", clean_number(mean), clean_number(std_dev)),
        Distribution::Triangular { min, mode, max } => format!("tri({}, {}, {})", clean_number(min), clean_number(mode), clean_number(max)),
        Distribution::Exponential { mean } => format!("exp({})", clean_number(mean)),
    }
}

fn bpsim_time_value(distribution: &Distribution) -> String {
    match *distribution {
        Distribution::Constant(value) => format!("<FloatingParameter value=\"{}\" timeUnit=\"min\"/>", clean_number(value)),
        Distribution::Uniform { min, max } => format!("<UniformDistribution min=\"{}\" max=\"{}\" timeUnit=\"min\"/>", clean_number(min), clean_number(max)),
        Distribution::Normal { mean, std_dev } => {
            format!("<NormalDistribution mean=\"{}\" standardDeviation=\"{}\" timeUnit=\"min\"/>", clean_number(mean), clean_number(std_dev))
        }
        Distribution::Triangular { min, mode, max } => {
            format!("<TriangularDistribution min=\"{}\" mode=\"{}\" max=\"{}\" timeUnit=\"min\"/>", clean_number(min), clean_number(mode), clean_number(max))
        }
        Distribution::Exponential { mean } => format!("<NegativeExponentialDistribution mean=\"{}\" timeUnit=\"min\"/>", clean_number(mean)),
    }
}

fn first_value<'a>(parameter: &'a Element) -> Option<&'a Element> {
    parameter.elements().find(|child| child.name.local != "ResultRequest")
}

fn time_parameter(parameter: &Element, base_factor: f64) -> Result<Distribution, String> {
    let value = first_value(parameter).ok_or_else(|| "it has no value.".to_string())?;
    let factor = match value.attr("timeUnit") {
        Some(unit) => time_unit_factor(unit).ok_or_else(|| format!("timeUnit \"{unit}\" is not a BPSim time unit."))?,
        None => base_factor,
    };
    let number = |name: &str| -> Result<f64, String> {
        value
            .attr(name)
            .ok_or_else(|| format!("{} has no {name} attribute.", value.name.local))?
            .trim()
            .parse::<f64>()
            .map_err(|_| format!("{name} in {} is not a number.", value.name.local))
    };
    let distribution = match value.name.local.as_str() {
        "FloatingParameter" | "NumericParameter" => Distribution::Constant(number("value")? * factor),
        "UniformDistribution" => Distribution::Uniform { min: number("min")? * factor, max: number("max")? * factor },
        "NormalDistribution" => Distribution::Normal { mean: number("mean")? * factor, std_dev: number("standardDeviation")? * factor },
        "TriangularDistribution" => Distribution::Triangular { min: number("min")? * factor, mode: number("mode")? * factor, max: number("max")? * factor },
        "NegativeExponentialDistribution" => Distribution::Exponential { mean: number("mean")? * factor },
        other => return Err(format!("the distribution {other} is not mapped.")),
    };
    distribution.validate().map_err(|error| error.to_string())?;
    Ok(distribution)
}

fn number_parameter(parameter: &Element) -> Result<(f64, Option<String>), String> {
    let value = parameter.elements().find(|child| child.name.local == "NumericParameter" || child.name.local == "FloatingParameter").ok_or_else(|| {
        "it needs a NumericParameter or FloatingParameter.".to_string()
    })?;
    let number = value
        .attr("value")
        .ok_or_else(|| format!("{} has no value attribute.", value.name.local))?
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("the value of {} is not a number.", value.name.local))?;
    if !number.is_finite() {
        return Err(format!("the value of {} is not a finite number.", value.name.local));
    }
    Ok((number, value.attr("currencyUnit").map(str::to_string)))
}

fn integer_parameter(parameter: &Element) -> Result<u64, String> {
    let (value, _) = number_parameter(parameter)?;
    if value.fract() != 0.0 || value < 1.0 || value > u64::MAX as f64 {
        return Err(format!("the value {} is not a whole number at least 1.", clean_number(value)));
    }
    Ok(value as u64)
}

fn probability_parameter(parameter: &Element) -> Result<f64, String> {
    let (value, _) = number_parameter(parameter)?;
    if !(0.0..=1.0).contains(&value) {
        return Err(format!("the probability {} is outside 0 to 1.", clean_number(value)));
    }
    Ok(value)
}

fn string_parameter(parameter: &Element) -> Result<Option<String>, String> {
    let Some(value) = parameter.elements().find(|child| child.name.local == "StringParameter") else {
        return Err("it needs a StringParameter.".to_string());
    };
    Ok(value.attr("value").map(|text| text.trim().to_string()).filter(|text| !text.is_empty()))
}

fn element_ref_local(reference: &str) -> String {
    reference.trim().rsplit(':').next().unwrap_or(reference.trim()).to_string()
}

fn ical_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            _ => out.push(c),
        }
    }
    out
}

fn ical_unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') | Some('N') => out.push('\n'),
            Some(',') => out.push(','),
            Some(';') => out.push(';'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The iCalendar VCALENDAR text for a named calendar definition: one VEVENT carrying the name, description and LayoutCraft
/// availability text (`X-LAYOUTCRAFT-AVAILABILITY`), with a fixed anchor DTSTART/DTEND so it is structurally valid iCalendar.
pub(crate) fn calendar_icalendar(def: &CalendarDef) -> String {
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//LayoutCraft//BPSim calendar subset//EN\r\nBEGIN:VEVENT\r\n");
    out.push_str(&format!("UID:{}\r\n", ical_escape(def.id.trim())));
    out.push_str(&format!("SUMMARY:{}\r\n", ical_escape(def.name.trim())));
    if !def.description.trim().is_empty() {
        out.push_str(&format!("DESCRIPTION:{}\r\n", ical_escape(def.description.trim())));
    }
    out.push_str("DTSTART:20240101T000000\r\nDTEND:20240102T000000\r\n");
    out.push_str(&format!("X-LAYOUTCRAFT-AVAILABILITY:{}\r\n", ical_escape(def.availability.trim())));
    out.push_str("END:VEVENT\r\nEND:VCALENDAR");
    out
}

/// Unfolds iCalendar lines (continuation lines start with a space or tab) and trims CR.
fn ical_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(line.to_string());
    }
    lines
}

fn parse_calendar(element: &Element, index: usize, notes: &mut Vec<String>) -> Option<BpsimCalendar> {
    let lines = ical_lines(&element.text());
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut availability: Option<String> = None;
    let mut saw_event = false;
    let mut in_event = false;
    for line in &lines {
        let trimmed = line.trim();
        match trimmed.to_ascii_uppercase().as_str() {
            "BEGIN:VEVENT" => {
                in_event = true;
                saw_event = true;
            }
            "END:VEVENT" => in_event = false,
            "END:VCALENDAR" | "BEGIN:VCALENDAR" | "END:VTIMEZONE" | "BEGIN:VTIMEZONE" => {}
            _ if in_event => {
                let Some((name, value)) = trimmed.split_once(':') else { continue };
                match name.trim().to_ascii_uppercase().as_str() {
                    "SUMMARY" => summary = Some(ical_unescape(value)),
                    "DESCRIPTION" => description = Some(ical_unescape(value)),
                    "X-LAYOUTCRAFT-AVAILABILITY" => availability = Some(ical_unescape(value)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let raw_name = element.attr("name").map(str::trim).filter(|name| !name.is_empty()).map(str::to_string);
    let name = raw_name
        .or_else(|| summary.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string))
        .unwrap_or_else(|| format!("Calendar {}", index + 1));
    let id = element.attr("id").map(str::trim).filter(|id| !id.is_empty()).map(str::to_string);
    let availability = match availability {
        Some(text) => text,
        None => {
            note(notes, format!("Calendar \"{name}\" is not mapped: it has no LayoutCraft availability text (X-LAYOUTCRAFT-AVAILABILITY) and iCalendar VEVENT rules are not converted."));
            return None;
        }
    };
    let availability = availability.trim().to_string();
    if let Err(error) = layoutcraft_sim::Calendar::parse(&availability) {
        note(notes, format!("Calendar \"{name}\" availability text is not valid: {error}."));
        return None;
    }
    if !saw_event {
        note(notes, format!("Calendar \"{name}\" has no VEVENT; its LayoutCraft availability text was still read."));
    }
    let description = description.unwrap_or_default();
    let description: String = description.chars().map(|c| if c.is_control() && !matches!(c, '\n' | '\r' | '\t') { ' ' } else { c }).take(MAX_CALENDAR_DESCRIPTION).collect();
    Some(BpsimCalendar { id, name, description: description.trim().to_string(), availability })
}

fn parse_element_parameters(element: &Element, base_factor: f64, notes: &mut Vec<String>) -> (Option<(String, Vec<(String, String)>)>, Option<(String, BpsimResource)>) {
    let Some(reference) = element.attr("elementRef").map(str::trim) else {
        note(notes, "An ElementParameters element has no elementRef and was skipped.".to_string());
        return (None, None);
    };
    if reference.is_empty() {
        note(notes, "An ElementParameters element has no elementRef and was skipped.".to_string());
        return (None, None);
    }
    let local = element_ref_local(reference);
    let mut rows: BTreeMap<String, String> = BTreeMap::new();
    let mut roles: Vec<String> = Vec::new();
    let mut quantity: Option<u64> = None;
    let mut fixed_cost: Option<f64> = None;
    let mut unit_cost: Option<f64> = None;
    let mut unit_cost_present = false;
    for group in element.elements() {
        match group.name.local.as_str() {
            "TimeParameters" => {
                for parameter in group.elements() {
                    match parameter.name.local.as_str() {
                        "ProcessingTime" => match time_parameter(parameter, base_factor) {
                            Ok(distribution) => {
                                rows.insert("SIM_Duration".to_string(), distribution_text(&distribution));
                            }
                            Err(error) => note(notes, format!("{local}: ProcessingTime: {error}")),
                        },
                        other => note(notes, format!("{local}: TimeParameters/{other} is not mapped.")),
                    }
                }
            }
            "ControlParameters" => {
                for parameter in group.elements() {
                    match parameter.name.local.as_str() {
                        "TriggerCount" => match integer_parameter(parameter) {
                            Ok(count) => {
                                rows.insert("SIM_TriggerCount".to_string(), count.to_string());
                            }
                            Err(error) => note(notes, format!("{local}: TriggerCount: {error}")),
                        },
                        "Probability" => match probability_parameter(parameter) {
                            Ok(fraction) => {
                                rows.insert("SIM_Probability".to_string(), clean_number(fraction * 100.0));
                            }
                            Err(error) => note(notes, format!("{local}: Probability: {error}")),
                        },
                        "InterTriggerTimer" => match time_parameter(parameter, base_factor) {
                            Ok(distribution) => {
                                rows.insert("SIM_InterArrival".to_string(), distribution_text(&distribution));
                            }
                            Err(error) => note(notes, format!("{local}: InterTriggerTimer: {error}")),
                        },
                        other => note(notes, format!("{local}: ControlParameters/{other} is not mapped.")),
                    }
                }
            }
            "CostParameters" => {
                for parameter in group.elements() {
                    match parameter.name.local.as_str() {
                        "FixedCost" => match number_parameter(parameter) {
                            Ok((value, currency)) => {
                                if value < 0.0 {
                                    note(notes, format!("{local}: FixedCost {} is negative and was skipped.", clean_number(value)));
                                } else {
                                    fixed_cost = Some(value);
                                }
                                if let Some(currency) = currency.filter(|unit| !unit.trim().is_empty()) {
                                    note(notes, format!("{local}: currencyUnit \"{currency}\" is not mapped."));
                                }
                            }
                            Err(error) => note(notes, format!("{local}: FixedCost: {error}")),
                        },
                        "UnitCost" => {
                            unit_cost_present = true;
                            match number_parameter(parameter) {
                                Ok((value, currency)) => {
                                    if value < 0.0 {
                                        note(notes, format!("{local}: UnitCost {} is negative and was skipped.", clean_number(value)));
                                    } else {
                                        unit_cost = Some(value);
                                    }
                                    if let Some(currency) = currency.filter(|unit| !unit.trim().is_empty()) {
                                        note(notes, format!("{local}: currencyUnit \"{currency}\" is not mapped."));
                                    }
                                }
                                Err(error) => note(notes, format!("{local}: UnitCost: {error}")),
                            }
                        }
                        other => note(notes, format!("{local}: CostParameters/{other} is not mapped.")),
                    }
                }
            }
            "ResourceParameters" => {
                for parameter in group.elements() {
                    match parameter.name.local.as_str() {
                        "Role" => match string_parameter(parameter) {
                            Ok(Some(role)) => {
                                if !roles.iter().any(|known| known == &role) {
                                    roles.push(role);
                                }
                            }
                            Ok(None) => note(notes, format!("{local}: an empty Role parameter was skipped.")),
                            Err(error) => note(notes, format!("{local}: Role: {error}")),
                        },
                        "Quantity" => match integer_parameter(parameter) {
                            Ok(count) => quantity = Some(count),
                            Err(error) => note(notes, format!("{local}: Quantity: {error}")),
                        },
                        other => note(notes, format!("{local}: ResourceParameters/{other} is not mapped.")),
                    }
                }
            }
            "VendorExtension" => note(notes, format!("{local}: VendorExtension is not mapped.")),
            other => note(notes, format!("{local}: {other} is not mapped.")),
        }
    }
    // A resource element (performer/role definition) carries a quantity or a unit cost and no Role parameter; an activity carries its
    // resource requirement as Role (and optionally quantity).
    let is_resource = roles.is_empty() && (quantity.is_some() || unit_cost.is_some());
    if is_resource {
        let settings = BpsimResource { count: quantity, fixed_cost, hourly_cost: unit_cost };
        return (None, Some((local, settings)));
    }
    if !roles.is_empty() {
        let mut text = roles.join("; ");
        if let Some(count) = quantity {
            if roles.len() == 1 {
                text = format!("{} x{count}", roles[0]);
            } else {
                note(notes, format!("{local}: ResourceParameters/Quantity is not mapped."));
            }
        }
        rows.insert("SIM_Resource".to_string(), text);
    }
    if let Some(value) = fixed_cost {
        rows.insert("SIM_ActivityCost".to_string(), clean_number(value));
    }
    if unit_cost_present {
        note(notes, format!("{local}: CostParameters/UnitCost is not mapped."));
    }
    let parsed_rows = if rows.is_empty() { None } else { Some((local, rows.into_iter().collect())) };
    (parsed_rows, None)
}

fn parse_scenario(scenario: &Element, index: usize, notes: &mut Vec<String>) -> BpsimScenario {
    let id = scenario
        .attr("id")
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            note(notes, format!("Scenario {} has no id; scenario_{} was used.", index + 1, index + 1));
            format!("scenario_{}", index + 1)
        });
    let name = scenario.attr("name").unwrap_or("").to_string();
    let description = scenario.attr("description").filter(|text| !text.trim().is_empty()).map(str::to_string);
    let mut seed = None;
    if let Some(text) = scenario.attr("seed").map(str::trim).filter(|text| !text.is_empty()) {
        match text.parse::<i64>() {
            Ok(value) if value >= 0 => seed = Some(value as u64),
            _ => note(notes, format!("Scenario seed \"{text}\" is not a non-negative whole number and was not mapped.")),
        }
    }
    let mut replications = None;
    if let Some(text) = scenario.attr("replication").map(str::trim).filter(|text| !text.is_empty()) {
        match text.parse::<i64>() {
            Ok(value) if (1..=10_000).contains(&value) => replications = Some(value as u64),
            _ => note(notes, format!("Scenario replication \"{text}\" is not from 1 to 10000 and was not mapped.")),
        }
    }
    for attribute in ["author", "vendor", "version", "inherits", "result", "created", "modified", "baseCurrencyUnit"] {
        if scenario.attr(attribute).is_some_and(|value| !value.trim().is_empty()) {
            note(notes, format!("Scenario attribute \"{attribute}\" is not mapped."));
        }
    }
    let mut base_factor = 1.0;
    if let Some(parameters) = scenario.elements().find(|child| child.name.local == "ScenarioParameters") {
        if let Some(unit) = parameters.attr("baseTimeUnit").filter(|unit| !unit.trim().is_empty()) {
            match time_unit_factor(unit) {
                Some(factor) => base_factor = factor,
                None => note(notes, format!("ScenarioParameters baseTimeUnit \"{unit}\" is not a BPSim time unit; minutes were used.")),
            }
        }
        for other in ["Start", "Duration", "Warmup", "PropertyParameters"] {
            if parameters.elements().any(|child| child.name.local == other) {
                note(notes, format!("ScenarioParameters/{other} is not mapped."));
            }
        }
        if parameters.attr("baseCurrencyUnit").is_some_and(|unit| !unit.trim().is_empty()) {
            note(notes, "Scenario attribute \"baseCurrencyUnit\" is not mapped.".to_string());
        }
        if parameters.attr("source").is_some() || parameters.attr("target").is_some() || parameters.attr("baseResultFrequency").is_some() {
            note(notes, "ScenarioParameters attributes for result frequency are not mapped.".to_string());
        }
    }
    let mut merged: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut resources: BTreeMap<String, BpsimResource> = BTreeMap::new();
    let mut calendars: Vec<BpsimCalendar> = Vec::new();
    for element in scenario.elements() {
        match element.name.local.as_str() {
            "ElementParameters" => {
                let (parsed_rows, resource) = parse_element_parameters(element, base_factor, notes);
                if let Some((local, rows)) = parsed_rows {
                    merged.entry(local).or_default().extend(rows);
                }
                if let Some((local, settings)) = resource {
                    let entry = resources.entry(local).or_default();
                    if settings.count.is_some() {
                        entry.count = settings.count;
                    }
                    if settings.fixed_cost.is_some() {
                        entry.fixed_cost = settings.fixed_cost;
                    }
                    if settings.hourly_cost.is_some() {
                        entry.hourly_cost = settings.hourly_cost;
                    }
                }
            }
            "Calendar" => {
                let index = calendars.len();
                if let Some(calendar) = parse_calendar(element, index, notes) {
                    calendars.push(calendar);
                }
            }
            "VendorExtension" => note(notes, "Scenario VendorExtension is not mapped.".to_string()),
            "ScenarioParameters" => {}
            other => note(notes, format!("Scenario element {other} is not mapped.")),
        }
    }
    let rows = merged.into_iter().map(|(element, rows)| (element, rows.into_iter().collect())).collect();
    BpsimScenario { id, name, description, seed, replications, rows, resources, calendars, notes: notes.clone() }
}

/// Parses a BPSim 1.0 or 2.0 `BPSimData` XML document into scenarios and mapped `SIM_*` rows. Everything not mapped is reported in each
/// scenario's notes; a wrong namespace, root, missing scenario or unreadable XML is an error.
pub fn parse_bpsim(bytes: &[u8]) -> Result<BpsimDocument, String> {
    let (root, _) = xml::parse(bytes).map_err(|error| format!("The BPSim XML could not be read: {error}"))?;
    if root.name.local != "BPSimData" {
        return Err(format!("The XML root is {}, not BPSimData.", root.name.local));
    }
    let namespace = root.name.ns.as_deref().unwrap_or("");
    let version = BpsimVersion::from_namespace(namespace).ok_or_else(|| {
        format!("The XML namespace \"{namespace}\" is not the BPSim 1.0 or 2.0 namespace ({BPSIM_1_NAMESPACE} or {BPSIM_2_NAMESPACE}).")
    })?;
    let mut scenarios = Vec::new();
    for (index, scenario) in root.elements().filter(|element| element.name.local == "Scenario").enumerate() {
        let mut notes = Vec::new();
        let parsed = parse_scenario(scenario, index, &mut notes);
        scenarios.push(parsed);
    }
    if scenarios.is_empty() {
        return Err("The BPSimData document has no Scenario.".to_string());
    }
    Ok(BpsimDocument { version, scenarios })
}

/// The ids of every flow node and sequence flow in `defs`, for checking which BPSim elementRefs exist in the imported model.
pub(crate) fn definitions_element_ids(defs: &layoutcraft_bpmn::model::Definitions) -> std::collections::HashSet<String> {
    fn collect(content: &FlowContent, out: &mut std::collections::HashSet<String>) {
        let mut nodes = Vec::new();
        let mut flows = Vec::new();
        crate::simulation::collect_elements(content, &mut nodes, &mut flows);
        out.extend(nodes);
        out.extend(flows);
    }
    let mut ids = std::collections::HashSet::new();
    for process in defs.processes() {
        collect(&process.content, &mut ids);
    }
    ids
}

/// What non-empty `BPSim*.xml` parts of a Bizagi `.bpm` give the importer: rows for the base drawing (a single BPSim Scenario) and named
/// scenarios (every BPSim Scenario; a single scenario also keeps its name, description, seed and replications as a named scenario).
pub(crate) struct BpsimPartsImport {
    pub base_rows: HashMap<String, Vec<(String, String)>>,
    pub scenarios: Vec<ScenarioDef>,
    pub resources: BTreeMap<String, BpsimResource>,
    pub calendars: Vec<BpsimCalendar>,
}

/// Applies BPSim Scenario Calendar definitions to model calendar definitions: an existing calendar matched by id or name (without
/// case) has its availability (and a non-empty description) updated, otherwise a new calendar is created (id the same when valid and
/// unused, else `cal_N`; unique name with ` (2)` when needed). Returns the names of the calendars touched.
pub(crate) fn apply_bpsim_calendars_to_meta(meta: &mut BpmnMeta, calendars: &[BpsimCalendar], notes: &mut Vec<String>) -> Vec<String> {
    fn valid_id(id: &str) -> bool {
        let mut chars = id.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && id.len() <= 128
    }
    let mut touched: Vec<String> = Vec::new();
    for calendar in calendars {
        let availability = calendar.availability.trim().to_string();
        if availability.is_empty() {
            continue;
        }
        let raw_id = calendar.id.as_deref().map(str::trim).filter(|id| !id.is_empty());
        if let Some(def) = meta.calendars.iter_mut().find(|def| {
            raw_id.is_some_and(|id| def.id == id) || def.name.eq_ignore_ascii_case(calendar.name.trim())
        }) {
            def.availability = availability.clone();
            if !calendar.description.trim().is_empty() {
                def.description = calendar.description.trim().to_string();
            }
            if let Err(error) = def.validate() {
                note(notes, format!("Calendar \"{}\" was not updated: {error}.", calendar.name));
                continue;
            }
            touched.push(def.name.clone());
            continue;
        }
        let sanitize = |text: &str, max: usize| -> String {
            text.chars()
                .map(|c| if c.is_control() && !matches!(c, '\n' | '\r' | '\t') { ' ' } else { c })
                .take(max)
                .collect::<String>()
                .trim()
                .to_string()
        };
        let base_name = {
            let raw = sanitize(&calendar.name, MAX_CALENDAR_NAME);
            if raw.is_empty() {
                sanitize(raw_id.unwrap_or("BPSim calendar"), MAX_CALENDAR_NAME)
            } else {
                raw
            }
        };
        let base_name = if base_name.is_empty() { "BPSim calendar".to_string() } else { base_name };
        let mut name = base_name.clone();
        let mut number = 2;
        while meta.calendars.iter().any(|def| def.name.eq_ignore_ascii_case(&name)) {
            let suffix = format!(" ({number})");
            let keep = MAX_CALENDAR_NAME.saturating_sub(suffix.chars().count());
            name = format!("{}{suffix}", base_name.chars().take(keep).collect::<String>());
            number += 1;
        }
        let existing_ids: Vec<String> = meta.calendars.iter().map(|def| def.id.clone()).collect();
        let id = match raw_id {
            Some(id) if valid_id(id) && !existing_ids.iter().any(|known| known == id) => id.to_string(),
            _ => {
                let mut counter = 1usize;
                loop {
                    let candidate = format!("cal_{counter}");
                    if !existing_ids.iter().any(|known| known == &candidate) {
                        break candidate;
                    }
                    counter += 1;
                }
            }
        };
        let description = sanitize(&calendar.description, MAX_CALENDAR_DESCRIPTION);
        let def = CalendarDef { id, name: name.clone(), description, availability };
        match def.validate() {
            Ok(()) => {
                note(notes, format!("Created calendar \"{name}\" from BPSim Calendar data."));
                touched.push(name);
                meta.calendars.push(def);
            }
            Err(error) => note(notes, format!("BPSim calendar \"{}\" was not created: {error}.", calendar.name)),
        }
    }
    touched.sort();
    touched.dedup();
    touched
}

/// Applies BPSim resource settings (`quantity`, `fixedCost`, `unitCost`) to model performer definitions: an existing performer matched
/// by id or name is updated, otherwise a new Role performer is created with the reference as its name (id the same when it is a valid
/// performer id, else `perf_N`). Returns the names of the performers touched.
pub(crate) fn apply_bpsim_resources_to_meta(meta: &mut BpmnMeta, resources: &BTreeMap<String, BpsimResource>, notes: &mut Vec<String>) -> Vec<String> {
    fn valid_id(id: &str) -> bool {
        let mut chars = id.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && id.len() <= 128
    }
    let mut touched: Vec<String> = Vec::new();
    for (reference, settings) in resources {
        let reference = reference.trim();
        if reference.is_empty() {
            continue;
        }
        if let Some(def) = meta.performers.iter_mut().find(|def| def.id == reference || def.name.eq_ignore_ascii_case(reference)) {
            if let Some(count) = settings.count {
                def.resource_count = Some(count);
            }
            if let Some(cost) = settings.fixed_cost {
                def.resource_fixed_cost = Some(cost);
            }
            if let Some(cost) = settings.hourly_cost {
                def.resource_hourly_cost = Some(cost);
            }
            touched.push(def.name.clone());
            continue;
        }
        let name: String = reference
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(MAX_PERFORMER_NAME)
            .collect::<String>()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let existing_ids: Vec<String> = meta.performers.iter().map(|def| def.id.clone()).collect();
        let id = if valid_id(&name) && !existing_ids.iter().any(|known| known == &name) {
            name.clone()
        } else {
            let mut number = 1usize;
            loop {
                let candidate = format!("perf_{number}");
                if !existing_ids.iter().any(|known| known == &candidate) {
                    break candidate;
                }
                number += 1;
            }
        };
        let def = PerformerDef {
            id,
            name: name.clone(),
            kind: PerformerKind::Role,
            description: String::new(),
            resource_count: settings.count,
            resource_fixed_cost: settings.fixed_cost,
            resource_hourly_cost: settings.hourly_cost,
            calendar: None,
        };
        match def.validate() {
            Ok(()) => {
                note(notes, format!("Created performer \"{name}\" from BPSim resource settings."));
                touched.push(name);
                meta.performers.push(def);
            }
            Err(error) => note(notes, format!("BPSim resource \"{reference}\" was not created: {error}.")),
        }
    }
    touched.sort();
    touched.dedup();
    touched
}

fn clean_scenario_name(raw: &str, id: &str, index: usize, taken: &[String]) -> String {
    let sanitize = |text: &str| -> String { text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect() };
    let mut name = sanitize(raw.trim());
    if name.is_empty() {
        name = sanitize(id.trim());
    }
    if name.is_empty() {
        name = format!("BPSim scenario {}", index + 1);
    }
    let short = |text: &str| -> String { text.chars().take(MAX_SCENARIO_NAME).collect() };
    name = short(&name);
    let mut candidate = name.clone();
    let mut number = 2;
    while taken.iter().any(|known| known.eq_ignore_ascii_case(&candidate)) {
        candidate = short(&format!("{name} ({number})"));
        number += 1;
    }
    candidate
}

fn scenario_def_from_bpsim(scenario: &BpsimScenario, index: usize, taken: &[String], overrides: std::collections::BTreeMap<String, Vec<(String, String)>>, notes: &mut Vec<String>) -> Option<ScenarioDef> {
    let name = clean_scenario_name(&scenario.name, &scenario.id, index, taken);
    let mut description: String = scenario
        .description
        .as_deref()
        .unwrap_or("")
        .chars()
        .map(|c| if c.is_control() && !matches!(c, '\n' | '\r' | '\t') { ' ' } else { c })
        .collect();
    if description.chars().count() > MAX_SCENARIO_DESCRIPTION {
        description = description.chars().take(MAX_SCENARIO_DESCRIPTION).collect();
        note(notes, format!("Scenario \"{name}\" description was cut to {MAX_SCENARIO_DESCRIPTION} characters."));
    }
    let def = ScenarioDef {
        id: format!("scn_{}", index + 1),
        name,
        description,
        level: None,
        seed: scenario.seed,
        replications: scenario.replications,
        overrides: overrides
            .into_iter()
            .map(|(element, rows)| (element, rows.into_iter().collect()))
            .collect(),
    };
    match def.validate() {
        Ok(()) => Some(def),
        Err(error) => {
            note(notes, format!("BPSim scenario \"{}\" was not stored as a named scenario: {error}.", scenario.id));
            None
        }
    }
}

pub(crate) fn bpsim_parts_import(
    parts: &[(String, Vec<u8>)],
    known_ids: &std::collections::HashSet<String>,
    notes: &mut Vec<String>,
) -> BpsimPartsImport {
    let mut parsed: Vec<(&str, BpsimDocument)> = Vec::new();
    for (part_name, bytes) in parts {
        match parse_bpsim(bytes) {
            Ok(document) => parsed.push((part_name.as_str(), document)),
            Err(error) => note(notes, format!("\"{part_name}\" was not read as BPSim: {error}")),
        }
    }
    let total: usize = parsed.iter().map(|(_, document)| document.scenarios.len()).sum();
    let single = total == 1;
    let mut imported = BpsimPartsImport { base_rows: HashMap::new(), scenarios: Vec::new(), resources: BTreeMap::new(), calendars: Vec::new() };
    let mut names: Vec<String> = Vec::new();
    let mut index = 0usize;
    for (part_name, document) in parsed {
        for scenario in &document.scenarios {
            let mut filtered: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
            let mut mapped = 0usize;
            if index == 0 {
                imported.resources = scenario.resources.clone();
                imported.calendars = scenario.calendars.clone();
            } else {
                if scenario.resources != imported.resources {
                    note(notes, format!("\"{part_name}\": resource settings differ between BPSim scenarios; only the first scenario's resource settings were used."));
                }
                if scenario.calendars != imported.calendars {
                    note(notes, format!("\"{part_name}\": calendars differ between BPSim scenarios; only the first scenario's calendars were used."));
                }
            }
            for (element, element_rows) in &scenario.rows {
                if !known_ids.contains(element) {
                    note(notes, format!("\"{part_name}\": BPSim parameters for \"{element}\" were not applied (no element with this id)."));
                    continue;
                }
                filtered.entry(element.clone()).or_default().extend(element_rows.iter().cloned());
                mapped += element_rows.len();
            }
            if single {
                for (element, element_rows) in &filtered {
                    imported.base_rows.entry(element.clone()).or_default().extend(element_rows.iter().cloned());
                }
                let has_metadata = !scenario.name.trim().is_empty() || scenario.description.is_some() || scenario.seed.is_some() || scenario.replications.is_some();
                if has_metadata {
                    if let Some(def) = scenario_def_from_bpsim(scenario, index, &names, BTreeMap::new(), notes) {
                        names.push(def.name.clone());
                        imported.scenarios.push(def);
                    }
                }
                note(
                    notes,
                    format!(
                        "\"{part_name}\" is {} data: scenario \"{}\" ({}) mapped {mapped} parameter(s).",
                        document.version.label(),
                        if scenario.name.trim().is_empty() { &scenario.id } else { &scenario.name },
                        scenario.id
                    ),
                );
            } else {
                if let Some(def) = scenario_def_from_bpsim(scenario, index, &names, filtered, notes) {
                    names.push(def.name.clone());
                    note(
                        notes,
                        format!(
                            "\"{part_name}\" is {} data: scenario \"{}\" ({}) mapped {mapped} parameter(s) as named scenario \"{}\" ({}).",
                            document.version.label(),
                            if scenario.name.trim().is_empty() { &scenario.id } else { &scenario.name },
                            scenario.id,
                            def.name,
                            def.id
                        ),
                    );
                    imported.scenarios.push(def);
                }
            }
            for item in &scenario.notes {
                note(notes, format!("\"{part_name}\": {item}"));
            }
            index += 1;
        }
    }
    if !single && total > 1 {
        note(notes, format!("{total} BPSim scenarios were mapped as named scenarios; the base drawing has no BPSim rows."));
    }
    imported
}

/// The BPMN element id -> Visio shape or connector id of every element on `page` (labels are not elements), for applying imported rows.
fn page_element_targets(engine: &Engine, page: usize) -> Result<(String, BTreeMap<String, String>), String> {
    let document = engine.document().ok_or("no document")?;
    let page_data = document.pages.get(page).ok_or("no such page")?;
    let mut targets: BTreeMap<String, String> = BTreeMap::new();
    for shape in &page_data.shapes {
        let Some(visio) = shape.visio_id.as_deref() else { continue };
        let rows: BTreeMap<&str, &str> = shape.data.iter().map(|row| (row.name.as_str(), row.value.as_str())).collect();
        if rows.contains_key("BPMN_LabelOf") {
            continue;
        }
        let id = rows
            .get("BPMN_Id")
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Shape_{visio}"));
        targets.entry(id).or_insert_with(|| visio.to_string());
    }
    for connector in &page_data.connectors {
        let Some(visio) = connector.visio_id.as_deref() else { continue };
        let rows = engine.shape_data(page, visio);
        let id = rows
            .get("BPMN_Id")
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Flow_{visio}"));
        targets.entry(id).or_insert_with(|| visio.to_string());
    }
    Ok((page_data.name.clone(), targets))
}

fn set_bpsim_row(engine: &mut Engine, page: usize, shape: &str, name: &str, value: &str) -> Result<(), String> {
    let row = json!({"name": name, "label": name, "value": value, "type": 0, "invisible": true});
    engine.edit(page, 17, &format!("{shape}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)
}

fn unique_scenario_def(existing: &[ScenarioDef], imported: ScenarioDef, next_id: &mut usize) -> ScenarioDef {
    let mut def = imported;
    loop {
        let candidate = format!("scn_{}", *next_id);
        *next_id += 1;
        if !existing.iter().any(|known| known.id == candidate) {
            def.id = candidate;
            break;
        }
    }
    let base_name = def.name.trim().to_string();
    let mut name = base_name.clone();
    let mut number = 2;
    while existing.iter().any(|known| known.name.eq_ignore_ascii_case(&name)) {
        let suffix = format!(" ({number})");
        let keep = MAX_SCENARIO_NAME.saturating_sub(suffix.chars().count());
        name = format!("{}{suffix}", base_name.chars().take(keep).collect::<String>());
        number += 1;
    }
    def.name = name;
    def
}

fn page_sim_elements(engine: &Engine, page: usize) -> Result<(String, BTreeMap<String, BTreeMap<String, String>>), String> {
    let document = engine.document().ok_or("no document")?;
    let page_data = document.pages.get(page).ok_or("no such page")?;
    let mut elements: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for shape in &page_data.shapes {
        let Some(visio) = shape.visio_id.as_deref() else { continue };
        let rows: BTreeMap<String, String> = shape.data.iter().map(|row| (row.name.clone(), row.value.clone())).collect();
        if rows.contains_key("BPMN_LabelOf") {
            continue;
        }
        let id = rows
            .get("BPMN_Id")
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Shape_{visio}"));
        let sim_rows: BTreeMap<String, String> = rows.into_iter().filter(|(name, _)| name.starts_with("SIM_")).collect();
        if !sim_rows.is_empty() {
            elements.entry(id).or_default().extend(sim_rows);
        }
    }
    for connector in &page_data.connectors {
        let Some(visio) = connector.visio_id.as_deref() else { continue };
        let rows = engine.shape_data(page, visio);
        let id = rows
            .get("BPMN_Id")
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Flow_{visio}"));
        let sim_rows: BTreeMap<String, String> = rows.into_iter().filter(|(name, _)| name.starts_with("SIM_")).collect();
        if !sim_rows.is_empty() {
            elements.entry(id).or_default().extend(sim_rows);
        }
    }
    Ok((page_data.name.clone(), elements))
}

fn bpsim_parameters_xml(elements: &BTreeMap<String, BTreeMap<String, String>>, resources: &BTreeMap<String, BpsimResource>, notes: &mut Vec<String>) -> String {
    let mut parameters = String::new();
    for (element, rows) in elements {
        let mut time_xml = String::new();
        let mut control_xml = String::new();
        let mut resource_xml = String::new();
        let mut cost_xml = String::new();
        if let Some(value) = rows.get("SIM_TriggerCount") {
            match value.trim().parse::<u64>() {
                Ok(count) if count >= 1 => control_xml.push_str(&format!("<TriggerCount><NumericParameter value=\"{count}\"/></TriggerCount>")),
                _ => note(notes, format!("{element}: SIM_TriggerCount \"{value}\" is not a whole number at least 1 and was not exported.")),
            }
        }
        if let Some(value) = rows.get("SIM_InterArrival") {
            match Distribution::parse(value) {
                Ok(distribution) => control_xml.push_str(&format!("<InterTriggerTimer>{}</InterTriggerTimer>", bpsim_time_value(&distribution))),
                Err(error) => note(notes, format!("{element}: SIM_InterArrival \"{value}\" is not valid and was not exported: {error}.")),
            }
        }
        if let Some(value) = rows.get("SIM_Probability") {
            match value.trim().parse::<f64>() {
                Ok(percent) if percent.is_finite() && (0.0..=100.0).contains(&percent) => {
                    control_xml.push_str(&format!("<Probability><FloatingParameter value=\"{}\"/></Probability>", clean_number(percent / 100.0)));
                }
                _ => note(notes, format!("{element}: SIM_Probability \"{value}\" is not a percentage from 0 to 100 and was not exported.")),
            }
        }
        if let Some(value) = rows.get("SIM_Duration") {
            match Distribution::parse(value) {
                Ok(distribution) => time_xml.push_str(&format!("<ProcessingTime>{}</ProcessingTime>", bpsim_time_value(&distribution))),
                Err(error) => note(notes, format!("{element}: SIM_Duration \"{value}\" is not valid and was not exported: {error}.")),
            }
        }
        if let Some(value) = rows.get("SIM_ActivityCost") {
            match value.trim().parse::<f64>() {
                Ok(cost) if cost.is_finite() && cost >= 0.0 => {
                    cost_xml.push_str(&format!("<FixedCost><FloatingParameter value=\"{}\"/></FixedCost>", clean_number(cost)));
                }
                _ => note(notes, format!("{element}: SIM_ActivityCost \"{value}\" is not a non-negative number and was not exported.")),
            }
        }
        if let Some(value) = rows.get("SIM_Resource") {
            let text = value.trim();
            if text.contains(';') || text.contains('|') {
                match crate::simulation::parse_resource_option(text) {
                    Ok((_, quantity)) if quantity > 1 => note(notes, format!("{element}: SIM_Resource \"{value}\" needs {quantity} units and was not exported to BPSim.")),
                    Ok(_) => note(notes, format!("{element}: SIM_Resource \"{value}\" uses groups or alternatives and was not exported to BPSim.")),
                    Err(error) => note(notes, format!("{element}: SIM_Resource \"{value}\" is not valid and was not exported: {error}.")),
                }
            } else {
                match crate::simulation::parse_resource_option(text) {
                    Ok((name, 1)) => resource_xml.push_str(&format!("<Role><StringParameter value=\"{}\"/></Role>", escape_html(&name))),
                    Ok((_, quantity)) => note(notes, format!("{element}: SIM_Resource \"{value}\" needs {quantity} units and was not exported to BPSim.")),
                    Err(error) => note(notes, format!("{element}: SIM_Resource \"{value}\" is not valid and was not exported: {error}.")),
                }
            }
        }
        for (name, value) in rows {
            match name.as_str() {
                "SIM_TriggerCount" | "SIM_Probability" | "SIM_InterArrival" | "SIM_Duration" | "SIM_ActivityCost" | "SIM_Resource" => {}
                "SIM_LoopCount" => note(notes, format!("{element}: SIM_LoopCount is a LayoutCraft product rule with no BPSim equivalent and was not exported.")),
                "SIM_StartDate" => note(notes, format!("{element}: SIM_StartDate is not exported as a BPSim Scenario Start yet.")),
                other => note(notes, format!("{element}: the simulation row {other} (\"{value}\") is not exported to BPSim.")),
            }
        }
        let mut body = String::new();
        if !time_xml.is_empty() {
            body.push_str(&format!("<TimeParameters>{time_xml}</TimeParameters>"));
        }
        if !control_xml.is_empty() {
            body.push_str(&format!("<ControlParameters>{control_xml}</ControlParameters>"));
        }
        if !resource_xml.is_empty() {
            body.push_str(&format!("<ResourceParameters>{resource_xml}</ResourceParameters>"));
        }
        if !cost_xml.is_empty() {
            body.push_str(&format!("<CostParameters>{cost_xml}</CostParameters>"));
        }
        if !body.is_empty() {
            parameters.push_str(&format!("    <ElementParameters elementRef=\"{}\">{body}</ElementParameters>\n", escape_html(element)));
        }
    }
    for (reference, resource) in resources {
        let mut resource_xml = String::new();
        let mut cost_xml = String::new();
        if let Some(count) = resource.count {
            resource_xml.push_str(&format!("<Quantity><NumericParameter value=\"{count}\"/></Quantity>"));
        }
        if let Some(cost) = resource.fixed_cost {
            cost_xml.push_str(&format!("<FixedCost><FloatingParameter value=\"{}\"/></FixedCost>", clean_number(cost)));
        }
        if let Some(cost) = resource.hourly_cost {
            cost_xml.push_str(&format!("<UnitCost><FloatingParameter value=\"{}\"/></UnitCost>", clean_number(cost)));
        }
        let mut body = String::new();
        if !resource_xml.is_empty() {
            body.push_str(&format!("<ResourceParameters>{resource_xml}</ResourceParameters>"));
        }
        if !cost_xml.is_empty() {
            body.push_str(&format!("<CostParameters>{cost_xml}</CostParameters>"));
        }
        if !body.is_empty() {
            parameters.push_str(&format!("    <ElementParameters elementRef=\"{}\">{body}</ElementParameters>\n", escape_html(reference)));
        }
    }
    parameters
}

fn bpsim_calendars_xml(calendars: &[CalendarDef]) -> String {
    let mut out = String::new();
    for def in calendars {
        out.push_str(&format!(
            "    <Calendar id=\"{}\" name=\"{}\">{}</Calendar>\n",
            escape_html(&def.id.trim()),
            escape_html(&def.name.trim()),
            escape_html(&calendar_icalendar(def))
        ));
    }
    out
}

fn bpsim_scenario_xml(
    id: &str,
    name: &str,
    description: Option<&str>,
    seed: Option<u64>,
    replications: Option<u64>,
    parameters: &str,
    calendars: &str,
    notes: &mut Vec<String>,
) -> String {
    let mut attributes = format!(" id=\"{}\" name=\"{}\"", escape_html(id), escape_html(name));
    if let Some(description) = description.filter(|text| !text.trim().is_empty()) {
        attributes.push_str(&format!(" description=\"{}\"", escape_html(description)));
    }
    if let Some(seed) = seed {
        if seed <= i64::MAX as u64 {
            attributes.push_str(&format!(" seed=\"{seed}\""));
        } else {
            note(notes, format!("Scenario \"{name}\": seed {seed} is above the BPSim signed 64-bit range and was not written."));
        }
    }
    if let Some(replications) = replications {
        attributes.push_str(&format!(" replication=\"{replications}\""));
    }
    format!("  <Scenario{attributes}>\n    <ScenarioParameters baseTimeUnit=\"min\"/>\n{parameters}{calendars}  </Scenario>\n")
}

impl Engine {
    /// The simulation parameters of `page` as a BPSim 1.0 or 2.0 `BPSimData` XML file. Without named scenarios it writes one Scenario
    /// (`scenario_1`, named after the page) from the page's `SIM_*` Shape Data rows; with named scenarios it writes one Scenario per
    /// named scenario (id, name, description, seed, replication and its effective rows: page rows merged with the scenario overrides).
    /// Mapped rows: `SIM_TriggerCount` -> ControlParameters/TriggerCount, `SIM_Probability` (percent) -> ControlParameters/Probability
    /// (fraction 0..1), `SIM_InterArrival` -> InterTriggerTimer, `SIM_Duration` -> ProcessingTime, `SIM_ActivityCost` -> FixedCost and a
    /// simple single `SIM_Resource` -> ResourceParameters/Role. Notes say what was left out; the drawing is not changed.
    pub fn export_bpsim(&self, page: usize, version: BpsimVersion) -> Result<BpsimExport, String> {
        let (page_name, base_elements) = page_sim_elements(self, page)?;
        let meta = self.bpmn_meta();
        let mut notes: Vec<String> = Vec::new();
        let mut resources: BTreeMap<String, BpsimResource> = BTreeMap::new();
        for def in &meta.performers {
            if def.resource_count.is_some() || def.resource_fixed_cost.is_some() || def.resource_hourly_cost.is_some() {
                let reference = if def.name.trim().is_empty() { def.id.clone() } else { def.name.trim().to_string() };
                resources.insert(
                    reference,
                    BpsimResource {
                        count: Some(def.resource_count.unwrap_or(1)),
                        fixed_cost: def.resource_fixed_cost,
                        hourly_cost: def.resource_hourly_cost,
                    },
                );
            }
        }
        if !resources.is_empty() {
            note(&mut notes, "Performer names are used as elementRef; kinds, descriptions and per-performer calendar references are not represented in BPSim. Only resource counts and costs were exported.".to_string());
        }
        let calendars_xml = bpsim_calendars_xml(&meta.calendars);
        if !meta.calendars.is_empty() {
            note(&mut notes, "Named calendar definitions are exported as Scenario Calendar entries carrying the LayoutCraft availability text in X-LAYOUTCRAFT-AVAILABILITY (iCalendar VEVENT recurrence rules are not converted).".to_string());
        }
        if meta.default_calendar.is_some() {
            note(&mut notes, "The default calendar is a LayoutCraft setting and is not represented in BPSim.".to_string());
        }
        let mut scenarios = String::new();
        if meta.scenarios.is_empty() {
            let parameters = bpsim_parameters_xml(&base_elements, &resources, &mut notes);
            if parameters.is_empty() {
                note(&mut notes, "The page has no simulation parameters to export.".to_string());
            }
            scenarios.push_str(&bpsim_scenario_xml("scenario_1", &page_name, None, None, None, &parameters, &calendars_xml, &mut notes));
        } else {
            let mut any_parameters = false;
            for def in &meta.scenarios {
                let mut effective = base_elements.clone();
                for (element, rows) in &def.overrides {
                    let entry = effective.entry(element.clone()).or_default();
                    for (row, value) in rows {
                        entry.insert(row.clone(), value.clone());
                    }
                }
                let mut scenario_notes: Vec<String> = Vec::new();
                let parameters = bpsim_parameters_xml(&effective, &resources, &mut scenario_notes);
                any_parameters |= !parameters.is_empty();
                if let Some(level) = &def.level {
                    scenario_notes.push(format!("the scenario level \"{level}\" is not represented in BPSim and was not exported."));
                }
                for item in scenario_notes {
                    note(&mut notes, format!("Scenario \"{}\": {item}", def.name));
                }
                scenarios.push_str(&bpsim_scenario_xml(&def.id, &def.name, Some(&def.description), def.seed, def.replications, &parameters, &calendars_xml, &mut notes));
            }
            if !any_parameters {
                note(&mut notes, "The page has no simulation parameters to export.".to_string());
            }
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<BPSimData xmlns=\"{}\">\n{scenarios}</BPSimData>\n",
            version.namespace()
        );
        Ok(BpsimExport { version, xml, notes })
    }

    /// Imports a standalone BPSim 1.0 or 2.0 `BPSimData` XML document into the existing drawing's `page`: the mapped rows are written
    /// as `SIM_*` Shape Data rows on the shapes and connectors whose BPMN ids match the `elementRef`s, and named scenarios are added
    /// to the model metadata. ONE undo step; a refused or unreadable document changes nothing. With one BPSim Scenario its rows go on
    /// the base page and, when it has a name, description, seed or replication, it is also kept as a named scenario; with several
    /// Scenarios each becomes a named scenario with its complete rows as overrides and the base rows on the page stay as they were.
    /// Existing rows not named by the document are kept; rows named by the document are replaced. Returns a JSON summary
    /// `{page, pageName, version, rows, elements, scenarios, notes}`; unmapped items and element refs not on the page are in `notes`.
    pub fn import_bpsim_xml(&mut self, page: usize, bytes: &[u8]) -> Result<String, String> {
        let document = parse_bpsim(bytes)?;
        let (page_name, targets) = page_element_targets(self, page)?;
        let page_had_sim_rows = !page_sim_elements(self, page)?.1.is_empty();
        let known: std::collections::HashSet<String> = targets.keys().cloned().collect();
        let mut notes: Vec<String> = Vec::new();
        let imported = bpsim_parts_import(&[("BPSimData".to_string(), bytes.to_vec())], &known, &mut notes);
        let depth = self.undo_depth();
        let mut rows = 0usize;
        let mut elements: Vec<String> = Vec::new();
        for (element, element_rows) in &imported.base_rows {
            let Some(target) = targets.get(element) else { continue };
            for (name, value) in element_rows {
                set_bpsim_row(self, page, target, name, value)?;
                rows += 1;
            }
            elements.push(element.clone());
        }
        elements.sort();
        elements.dedup();
        let mut added: Vec<String> = Vec::new();
        let had_scenarios = !imported.scenarios.is_empty();
        let has_resources = !imported.resources.is_empty();
        let has_calendars = !imported.calendars.is_empty();
        let mut resource_names: Vec<String> = Vec::new();
        let mut calendar_names: Vec<String> = Vec::new();
        if had_scenarios || has_resources || has_calendars {
            let mut meta = self.bpmn_meta();
            let existing_scenarios = meta.scenarios.clone();
            let mut next_id = 1usize;
            let mut to_add: Vec<ScenarioDef> = Vec::new();
            for def in imported.scenarios {
                let taken: Vec<ScenarioDef> = existing_scenarios.iter().chain(to_add.iter()).cloned().collect();
                let mut unique = unique_scenario_def(&taken, def, &mut next_id);
                // a new scenario id always comes from next_id and is checked against every taken id above
                while existing_scenarios.iter().chain(to_add.iter()).any(|known| known.id == unique.id) {
                    let candidate = format!("scn_{next_id}");
                    next_id += 1;
                    unique.id = candidate;
                }
                unique.validate()?;
                added.push(format!("{} ({})", unique.name, unique.id));
                to_add.push(unique);
            }
            meta.scenarios.extend(to_add);
            if has_resources {
                resource_names = apply_bpsim_resources_to_meta(&mut meta, &imported.resources, &mut notes);
            }
            if has_calendars {
                calendar_names = apply_bpsim_calendars_to_meta(&mut meta, &imported.calendars, &mut notes);
            }
            self.write_bpmn_meta(&meta, true)?;
        }
        if self.undo_depth() > depth {
            self.collapse_history(depth);
        }
        if imported.base_rows.is_empty() && had_scenarios && page_had_sim_rows {
            note(&mut notes, "The base drawing keeps its existing Shape Data rows; the imported rows are in the named scenarios.".to_string());
        }
        Ok(json!({
            "page": page,
            "pageName": page_name,
            "version": document.version.label(),
            "rows": rows,
            "elements": elements,
            "scenarios": added,
            "resources": resource_names,
            "calendars": calendar_names,
            "notes": notes,
        })
        .to_string())
    }
}
