//! Process > Simulate (docs/79-simulation.md, SIM-20): the process simulation window.
//!
//! It runs `Engine::simulate_page` for the shown page and level and shows the results, or the findings with a link that selects the shape each
//! one is about. It never changes the drawing. The level strip has the levels built today (1 Validation, 2 Time, 3 Resources and
//! 4 Calendars). Exporting writes the results as CSV through the same save dialog as the other lists.
use eframe::egui;
use layoutcraft_engine::simulation::{
    ActivityResult, ActivityTimeResult, EndEventResult, FlowResult, Level2Results, Level3Results, ResourceResult, SimulationIssue, SimulationLevel,
    SimulationOptions, SimulationResults, SimulationRun, Stats, Stuck,
};
use layoutcraft_engine::bpmn_scenarios::ScenarioDef;
use layoutcraft_engine::Engine;
use serde_json::{json, Map, Value};

use crate::i18n;

/// The Process > Simulate window and its last run.
#[derive(Clone, Debug)]
pub(crate) struct SimulationWindow {
    pub(crate) open: bool,
    pub(crate) level: SimulationLevel,
    /// The scenario name shown in the window (the selected scenario's name or the base drawing's label for CSV).
    pub(crate) scenario: String,
    /// The named scenarios from the model metadata.
    pub(crate) scenarios: Vec<ScenarioDef>,
    /// The selected named scenario, or None for the base drawing.
    pub(crate) selected_scenario: Option<String>,
    pub(crate) scenario_status: String,
    pub(crate) override_element: String,
    pub(crate) override_row: String,
    pub(crate) override_value: String,
    /// The page the last run was for.
    pub(crate) page: Option<usize>,
    pub(crate) run: Option<SimulationRun>,
    /// The resource detail tab chosen in Level 3 results, by resource id; None shows the Summary tab.
    pub(crate) resource_tab: Option<String>,
    /// Whether error findings are framed on the drawing while the window is open (read-only simulation view).
    pub(crate) highlight_problems: bool,
    /// Why the engine could not read the page at all (no document, no such page, an export failure other than a page without BPMN shapes).
    pub(crate) failure: Option<String>,
}

impl Default for SimulationWindow {
    fn default() -> Self {
        Self {
            open: false,
            level: SimulationLevel::Validation,
            scenario: i18n::tr("simulate.scenario_default"),
            scenarios: Vec::new(),
            selected_scenario: None,
            scenario_status: String::new(),
            override_element: String::new(),
            override_row: String::new(),
            override_value: String::new(),
            page: None,
            run: None,
            resource_tab: None,
            highlight_problems: true,
            failure: None,
        }
    }
}

/// What the window asks the app to do after a frame: select a shape named by a finding, export the results or open the what-if window.
#[derive(Default)]
pub(crate) struct Outcome {
    pub(crate) select_shape: Option<String>,
    pub(crate) export_csv: bool,
    pub(crate) open_whatif: bool,
}

fn level_from_name(text: &str) -> Option<SimulationLevel> {
    match text {
        "validation" => Some(SimulationLevel::Validation),
        "time" => Some(SimulationLevel::Time),
        "resources" => Some(SimulationLevel::Resources),
        "calendars" => Some(SimulationLevel::Calendars),
        _ => None,
    }
}

fn overrides_json(overrides: &std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>) -> Value {
    let mut elements = Map::new();
    for (element, rows) in overrides {
        let mut object = Map::new();
        for (row, value) in rows {
            object.insert(row.clone(), json!(value));
        }
        elements.insert(element.clone(), Value::Object(object));
    }
    Value::Object(elements)
}

impl SimulationWindow {
    pub(crate) fn options(&self) -> SimulationOptions {
        match self.level {
            SimulationLevel::Validation => SimulationOptions::validation(),
            SimulationLevel::Time => SimulationOptions::time(),
            SimulationLevel::Resources => SimulationOptions::resources(),
            SimulationLevel::Calendars => SimulationOptions::calendars(),
        }
    }

    /// Runs the simulation of `page` at the chosen level (or the selected named scenario with its own level, seed and overrides) and
    /// keeps the result; the drawing is not changed.
    pub(crate) fn refresh(&mut self, engine: &Engine, page: usize) {
        self.page = Some(page);
        self.resource_tab = None;
        self.scenarios = engine.bpmn_scenarios_page().definitions;
        if let Some(id) = &self.selected_scenario {
            if !self.scenarios.iter().any(|scenario| &scenario.id == id) {
                self.selected_scenario = None;
            }
        }
        let options = self.options();
        let result = match &self.selected_scenario {
            Some(id) => engine.simulate_page_scenario(page, id, &options),
            None => engine.simulate_page(page, &options),
        };
        match result {
            Ok(run) => {
                self.run = Some(run);
                self.failure = None;
            }
            Err(error) => {
                self.run = None;
                self.failure = Some(error);
            }
        }
    }

    /// The results of the last run as CSV text, when it has results.
    pub(crate) fn csv(&self, page_name: &str) -> Option<String> {
        results_csv(self.run.as_ref()?, page_name, &self.scenario)
    }

    /// Shapes and connectors named by error findings of the last run, for framing on the drawing.
    pub(crate) fn problem_shapes(&self) -> Vec<String> {
        self.run.as_ref().map(SimulationRun::error_shapes).unwrap_or_default()
    }
}

fn fmt_num(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn element_label(name: &Option<String>, id: &str) -> String {
    match name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{name} ({id})"),
        None => id.to_string(),
    }
}

fn stat_cell(stats: Option<&Stats>) -> String {
    match stats {
        Some(stats) => format!("{} / {} ± {} / {}", fmt_num(stats.min), fmt_num(stats.mean), fmt_num(stats.std_dev), fmt_num(stats.max)),
        None => "-".to_string(),
    }
}

fn issue_row(ui: &mut egui::Ui, issue: &SimulationIssue, select: &mut Option<String>) {
    ui.horizontal(|ui| {
        ui.strong(format!("{} ({})", issue.severity, issue.rule));
        if let Some(id) = &issue.shape {
            if ui.link(i18n::trf("simulate.select", &[("id", id)])).on_hover_text(i18n::tr("simulate.select_hover")).clicked() {
                *select = Some(id.clone());
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(12.0);
        ui.label(i18n::engine(&issue.message));
    });
}

fn flow_row(ui: &mut egui::Ui, flow: &FlowResult) {
    ui.label(element_label(&flow.name, &flow.id));
    ui.label(flow.tokens.to_string());
    ui.end_row();
}

fn draw_counts(ui: &mut egui::Ui, flows: &[FlowResult], end_events: &[EndEventResult], stuck: &[Stuck]) {
    let activated: Vec<&FlowResult> = flows.iter().filter(|flow| flow.tokens > 0).collect();
    if !activated.is_empty() {
        ui.label(egui::RichText::new(i18n::tr("simulate.flows")).strong());
        egui::Grid::new("simulate-flows").striped(true).show(ui, |ui| {
            ui.strong(i18n::tr("simulate.col.flow"));
            ui.strong(i18n::tr("simulate.col.tokens"));
            ui.end_row();
            for flow in &activated {
                flow_row(ui, flow);
            }
        });
    }
    if !end_events.is_empty() {
        ui.label(egui::RichText::new(i18n::tr("simulate.end_events")).strong());
        egui::Grid::new("simulate-end-events").striped(true).show(ui, |ui| {
            ui.strong(i18n::tr("simulate.col.element"));
            ui.strong(i18n::tr("simulate.col.tokens"));
            ui.end_row();
            for end in end_events {
                ui.label(element_label(&end.name, &end.id));
                ui.label(end.tokens.to_string());
                ui.end_row();
            }
        });
    }
    if !stuck.is_empty() {
        ui.label(egui::RichText::new(i18n::tr("simulate.stuck")).strong());
        egui::Grid::new("simulate-stuck").striped(true).show(ui, |ui| {
            ui.strong(i18n::tr("simulate.col.element"));
            ui.strong(i18n::tr("simulate.col.tokens"));
            ui.strong(i18n::tr("simulate.col.reason"));
            ui.end_row();
            for stuck in stuck {
                ui.label(element_label(&stuck.name, &stuck.element));
                ui.label(stuck.tokens.to_string());
                ui.label(stuck.reason);
                ui.end_row();
            }
        });
    }
}

fn draw_validation(ui: &mut egui::Ui, results: &layoutcraft_engine::simulation::Level1Results) {
    ui.label(i18n::trf(
        "simulate.validation_summary",
        &[
            ("trigger", &results.trigger_tokens.to_string()),
            ("finished", &results.finished_tokens.to_string()),
            ("unfinished", &results.unfinished_tokens.to_string()),
        ],
    ));
    ui.add_space(4.0);
    if !results.activities.is_empty() {
        ui.label(egui::RichText::new(i18n::tr("simulate.activities")).strong());
        egui::Grid::new("simulate-activities").striped(true).show(ui, |ui| {
            ui.strong(i18n::tr("simulate.col.element"));
            ui.strong(i18n::tr("simulate.col.kind"));
            ui.strong(i18n::tr("simulate.col.tokens"));
            ui.end_row();
            for activity in &results.activities {
                activity_row(ui, activity);
            }
        });
    }
    draw_counts(ui, &results.flows, &results.end_events, &results.stuck);
}

fn activity_row(ui: &mut egui::Ui, activity: &ActivityResult) {
    ui.label(element_label(&activity.name, &activity.id));
    ui.label(activity.kind);
    ui.label(activity.tokens.to_string());
    ui.end_row();
}

fn time_row(ui: &mut egui::Ui, activity: &ActivityTimeResult) {
    ui.label(element_label(&activity.name, &activity.id));
    ui.label(activity.kind);
    ui.label(activity.tokens.to_string());
    ui.label(stat_cell(activity.wait.as_ref()));
    ui.label(stat_cell(activity.service.as_ref()));
    ui.label(stat_cell(activity.throughput.as_ref()));
    ui.end_row();
}

fn draw_time(ui: &mut egui::Ui, results: &layoutcraft_engine::simulation::Level2Results) {
    if let Some(throughput) = &results.throughput {
        let makespan = results.makespan.map(fmt_num).unwrap_or_else(|| "-".to_string());
        ui.label(i18n::trf(
            "simulate.time_summary",
            &[
                ("min", &fmt_num(throughput.min)),
                ("max", &fmt_num(throughput.max)),
                ("mean", &fmt_num(throughput.mean)),
                ("sum", &fmt_num(throughput.sum)),
                ("makespan", &makespan),
            ],
        ));
    } else {
        ui.label(i18n::tr("simulate.no_time"));
    }
    ui.label(i18n::trf("simulate.total_wait", &[("total", &fmt_num(results.total_wait))]));
    ui.add_space(4.0);
    if !results.activities.is_empty() {
        ui.label(egui::RichText::new(i18n::tr("simulate.activities")).strong());
        egui::Grid::new("simulate-activities").striped(true).show(ui, |ui| {
            ui.strong(i18n::tr("simulate.col.element"));
            ui.strong(i18n::tr("simulate.col.kind"));
            ui.strong(i18n::tr("simulate.col.tokens"));
            ui.strong(i18n::tr("simulate.col.wait"));
            ui.strong(i18n::tr("simulate.col.service"));
            ui.strong(i18n::tr("simulate.col.throughput"));
            ui.end_row();
            for activity in &results.activities {
                time_row(ui, activity);
            }
        });
    }
    draw_counts(ui, &results.flows, &results.end_events, &results.stuck);
}

fn draw_resources(ui: &mut egui::Ui, results: &Level3Results, resource_tab: &mut Option<String>) {
    draw_time(ui, &results.time);
    if results.resources.is_empty() {
        return;
    }
    if let Some(id) = resource_tab.as_ref() {
        if !results.resources.iter().any(|resource| &resource.id == id) {
            *resource_tab = None;
        }
    }
    ui.add_space(4.0);
    ui.label(i18n::trf(
        "simulate.cost_summary",
        &[
            ("fixed", &fmt_num(results.costs.total_fixed_cost)),
            ("unit", &fmt_num(results.costs.total_unit_cost)),
            ("total", &fmt_num(results.costs.total_cost)),
        ],
    ));
    match results.resources.iter().find(|resource| resource.bottleneck_rank == Some(1)) {
        Some(top) => {
            let name = element_label(&Some(top.name.clone()), &top.id);
            ui.label(i18n::trf(
                "simulate.bottleneck_summary",
                &[("name", &name), ("utilization", &format!("{}%", fmt_num(top.utilization)))],
            ));
        }
        None => {
            ui.label(i18n::tr("simulate.no_bottleneck"));
        }
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(resource_tab.is_none(), i18n::tr("simulate.resource_summary_tab")).clicked() {
            *resource_tab = None;
        }
        for resource in &results.resources {
            let selected = resource_tab.as_deref() == Some(resource.id.as_str());
            if ui.selectable_label(selected, resource.name.clone()).clicked() {
                *resource_tab = Some(resource.id.clone());
            }
        }
    });
    ui.add_space(4.0);
    match resource_tab.as_ref().and_then(|id| results.resources.iter().find(|resource| &resource.id == id)) {
        Some(resource) => draw_resource_tab(ui, results, resource),
        None => draw_resource_table(ui, &results.resources),
    }
}

fn draw_resource_table(ui: &mut egui::Ui, resources: &[ResourceResult]) {
    ui.label(egui::RichText::new(i18n::tr("simulate.resources")).strong());
    egui::Grid::new("simulate-resources").striped(true).show(ui, |ui| {
        ui.strong(i18n::tr("simulate.col.resource"));
        ui.strong(i18n::tr("simulate.col.rank"));
        ui.strong(i18n::tr("simulate.col.capacity"));
        ui.strong(i18n::tr("simulate.col.available"));
        ui.strong(i18n::tr("simulate.col.busy"));
        ui.strong(i18n::tr("simulate.col.idle"));
        ui.strong(i18n::tr("simulate.col.utilization"));
        ui.strong(i18n::tr("simulate.col.acquisitions"));
        ui.strong(i18n::tr("simulate.col.wait"));
        ui.strong(i18n::tr("simulate.col.fixed_cost"));
        ui.strong(i18n::tr("simulate.col.unit_cost"));
        ui.strong(i18n::tr("simulate.col.total_cost"));
        ui.end_row();
        for resource in resources {
            resource_row(ui, resource);
        }
    });
}

fn resource_row(ui: &mut egui::Ui, resource: &ResourceResult) {
    ui.label(element_label(&Some(resource.name.clone()), &resource.id));
    ui.label(resource.bottleneck_rank.map(|rank| rank.to_string()).unwrap_or_else(|| "-".to_string()));
    ui.label(resource.capacity.to_string());
    ui.label(fmt_num(resource.available_time));
    ui.label(fmt_num(resource.busy_time));
    ui.label(fmt_num(resource.idle_time));
    ui.label(format!("{}%", fmt_num(resource.utilization)));
    ui.label(resource.acquisitions.to_string());
    ui.label(stat_cell(resource.wait.as_ref()));
    ui.label(fmt_num(resource.fixed_cost));
    ui.label(fmt_num(resource.unit_cost));
    ui.label(fmt_num(resource.total_cost));
    ui.end_row();
}

fn draw_stats_grid(ui: &mut egui::Ui, id: &str, stats: Option<&Stats>) {
    egui::Grid::new(id).striped(true).show(ui, |ui| {
        for key in ["simulate.col.count", "simulate.col.min", "simulate.col.max", "simulate.col.mean", "simulate.col.std_dev", "simulate.col.sum"] {
            ui.strong(i18n::tr(key));
        }
        ui.end_row();
        match stats {
            Some(stats) => {
                ui.label(stats.count.to_string());
                ui.label(fmt_num(stats.min));
                ui.label(fmt_num(stats.max));
                ui.label(fmt_num(stats.mean));
                ui.label(fmt_num(stats.std_dev));
                ui.label(fmt_num(stats.sum));
            }
            None => {
                for _ in 0..6 {
                    ui.label("-");
                }
            }
        }
        ui.end_row();
    });
}

fn draw_resource_tab(ui: &mut egui::Ui, results: &Level3Results, resource: &ResourceResult) {
    ui.label(egui::RichText::new(i18n::trf("simulate.resource_tab_title", &[("name", &resource.name), ("id", &resource.id)])).strong());
    match resource.bottleneck_rank {
        Some(rank) => ui.label(i18n::trf("simulate.resource_rank", &[("rank", &rank.to_string())])),
        None => ui.label(i18n::tr("simulate.resource_unranked")),
    };
    egui::Grid::new(format!("simulate-resource-details-{}", resource.id)).striped(true).show(ui, |ui| {
        ui.label(i18n::tr("simulate.col.capacity"));
        ui.label(resource.capacity.to_string());
        ui.end_row();
        ui.label(i18n::tr("simulate.col.calendar"));
        ui.label(resource.calendar.clone().unwrap_or_else(|| i18n::tr("simulate.calendar_always")));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.available"));
        ui.label(fmt_num(resource.available_time));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.busy"));
        ui.label(fmt_num(resource.busy_time));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.idle"));
        ui.label(fmt_num(resource.idle_time));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.utilization"));
        ui.label(format!("{}%", fmt_num(resource.utilization)));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.acquisitions"));
        ui.label(resource.acquisitions.to_string());
        ui.end_row();
        ui.label(i18n::tr("simulate.col.fixed_cost"));
        ui.label(fmt_num(resource.fixed_cost));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.hourly_cost"));
        ui.label(fmt_num(resource.hourly_cost));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.unit_cost"));
        ui.label(fmt_num(resource.unit_cost));
        ui.end_row();
        ui.label(i18n::tr("simulate.col.total_cost"));
        ui.label(fmt_num(resource.total_cost));
        ui.end_row();
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(i18n::tr("simulate.resource_wait")).strong());
    draw_stats_grid(ui, &format!("simulate-resource-wait-{}", resource.id), resource.wait.as_ref());
    ui.add_space(4.0);
    ui.label(egui::RichText::new(i18n::tr("simulate.resource_activities")).strong());
    let acquired: Vec<&ActivityTimeResult> =
        results.time.activities.iter().filter(|activity| resource.activities.iter().any(|id| id == &activity.id)).collect();
    if acquired.is_empty() {
        ui.label(i18n::tr("simulate.resource_no_activities"));
        return;
    }
    egui::Grid::new(format!("simulate-resource-activities-{}", resource.id)).striped(true).show(ui, |ui| {
        ui.strong(i18n::tr("simulate.col.element"));
        ui.strong(i18n::tr("simulate.col.kind"));
        ui.strong(i18n::tr("simulate.col.tokens"));
        ui.strong(i18n::tr("simulate.col.wait"));
        ui.strong(i18n::tr("simulate.col.service"));
        ui.strong(i18n::tr("simulate.col.throughput"));
        ui.end_row();
        for activity in acquired {
            time_row(ui, activity);
        }
    });
}

/// Draws the window when it is open and refreshes it for a new page; returns what the app should do after the frame.
pub(crate) fn show(ctx: &egui::Context, window: &mut SimulationWindow, engine: &mut Engine, page: usize, page_name: &str) -> Outcome {
    let mut outcome = Outcome::default();
    if !window.open {
        return outcome;
    }
    // The results are about one page: showing another page runs that page.
    if window.page != Some(page) {
        window.refresh(engine, page);
    }
    let mut open = true;
    let mut rerun = false;
    let mut level_changed = false;
    let mut select_scenario: Option<Option<String>> = None;
    let mut new_scenario = false;
    let mut duplicate_scenario = false;
    let mut delete_scenario = false;
    let mut add_override = false;
    let mut remove_override: Option<(String, String)> = None;
    let mut resource_tab = window.resource_tab.clone();
    let scenarios_snapshot = window.scenarios.clone();
    let selected_def = window
        .selected_scenario
        .as_ref()
        .and_then(|id| scenarios_snapshot.iter().find(|scenario| &scenario.id == id))
        .cloned();
    egui::Window::new(i18n::tr("simulate.title")).open(&mut open).collapsible(false).default_width(820.0).default_height(620.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(i18n::trf("simulate.page", &[("name", page_name)])).strong());
            ui.separator();
            let before = window.level;
            ui.selectable_value(&mut window.level, SimulationLevel::Validation, i18n::tr("simulate.level_one"));
            ui.selectable_value(&mut window.level, SimulationLevel::Time, i18n::tr("simulate.level_two"));
            ui.selectable_value(&mut window.level, SimulationLevel::Resources, i18n::tr("simulate.level_three"));
            ui.selectable_value(&mut window.level, SimulationLevel::Calendars, i18n::tr("simulate.level_four"));
            level_changed = window.level != before;
        });
        ui.add(egui::Label::new(egui::RichText::new(i18n::tr("simulate.read_only")).small().weak()).wrap());
        ui.horizontal(|ui| {
            let label = ui.label(i18n::tr("simulate.scenario"));
            ui.add(egui::TextEdit::singleline(&mut window.scenario).desired_width(220.0)).labelled_by(label.id);
            if ui.button(i18n::tr("simulate.run")).clicked() {
                rerun = true;
            }
            let can_export = window.run.as_ref().is_some_and(|run| run.results.is_some());
            if ui.add_enabled(can_export, egui::Button::new(i18n::tr("simulate.save"))).clicked() {
                outcome.export_csv = true;
            }
            let has_problem_shapes = window.run.as_ref().is_some_and(|run| !run.error_shapes().is_empty());
            ui.add_enabled(has_problem_shapes, egui::Checkbox::new(&mut window.highlight_problems, i18n::tr("simulate.highlight_problems")));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(i18n::tr("simulate.scenario_tabs")).strong());
            if ui.selectable_label(window.selected_scenario.is_none(), i18n::tr("simulate.scenario_base")).clicked() {
                select_scenario = Some(None);
            }
            for def in &scenarios_snapshot {
                let selected = window.selected_scenario.as_deref() == Some(def.id.as_str());
                if ui.selectable_label(selected, def.name.clone()).clicked() {
                    select_scenario = Some(Some(def.id.clone()));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n::tr("simulate.scenario_new")).clicked() {
                new_scenario = true;
            }
            if ui.add_enabled(window.selected_scenario.is_some(), egui::Button::new(i18n::tr("simulate.scenario_duplicate"))).clicked() {
                duplicate_scenario = true;
            }
            if ui.add_enabled(window.selected_scenario.is_some(), egui::Button::new(i18n::tr("simulate.scenario_delete"))).clicked() {
                delete_scenario = true;
            }
            if ui.button(i18n::tr("simulate.compare")).clicked() {
                outcome.open_whatif = true;
            }
        });
        if !window.scenario_status.is_empty() {
            ui.label(window.scenario_status.as_str());
        }
        if let Some(def) = selected_def.as_ref() {
            if let Some(count) = def.replications.filter(|count| *count > 1) {
                ui.label(i18n::trf("simulate.scenario_replications_note", &[("count", &count.to_string())]));
            }
            ui.separator();
            ui.label(egui::RichText::new(i18n::tr("simulate.overrides_heading")).strong());
            if def.overrides.is_empty() {
                ui.label(i18n::tr("simulate.overrides_none"));
            }
            for (element, rows) in &def.overrides {
                for (row, value) in rows {
                    ui.horizontal(|ui| {
                        ui.label(format!("{element} · {row} = {value}"));
                        if ui.button(i18n::tr("simulate.override_remove")).clicked() {
                            remove_override = Some((element.clone(), row.clone()));
                        }
                    });
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(i18n::tr("simulate.override_element"));
                ui.add(egui::TextEdit::singleline(&mut window.override_element).desired_width(110.0));
                ui.label(i18n::tr("simulate.override_row"));
                ui.add(
                    egui::TextEdit::singleline(&mut window.override_row)
                        .desired_width(130.0)
                        .hint_text(i18n::tr("simulate.override_row_hint")),
                );
                ui.label(i18n::tr("simulate.override_value"));
                ui.add(egui::TextEdit::singleline(&mut window.override_value).desired_width(110.0));
                if ui.button(i18n::tr("simulate.override_add")).clicked() {
                    add_override = true;
                }
            });
        }
        ui.separator();
        if let Some(failure) = &window.failure {
            ui.label(i18n::engine(failure));
            return;
        }
        let Some(run) = &window.run else {
            return;
        };
        ui.label(i18n::trf("simulate.estimate", &[("seed", &run.seed.to_string())]));
        let errors: Vec<&SimulationIssue> = run.issues.iter().filter(|issue| issue.severity == "error").collect();
        let notes: Vec<&SimulationIssue> = run.issues.iter().filter(|issue| issue.severity != "error").collect();
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            if !errors.is_empty() {
                ui.label(egui::RichText::new(i18n::tr("simulate.problems")).strong());
                for issue in &errors {
                    issue_row(ui, issue, &mut outcome.select_shape);
                }
                ui.add_space(4.0);
            }
            if let Some(results) = &run.results {
                match results {
                    SimulationResults::Validation(results) => draw_validation(ui, results),
                    SimulationResults::Time(results) => draw_time(ui, results),
                    SimulationResults::Resources(results) | SimulationResults::Calendars(results) => {
                        draw_resources(ui, results, &mut resource_tab)
                    }
                }
            }
            if !notes.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(i18n::tr("simulate.notes")).strong());
                for issue in &notes {
                    issue_row(ui, issue, &mut outcome.select_shape);
                }
            }
        });
    });
    window.resource_tab = resource_tab;
    if let Some(choice) = select_scenario {
        window.selected_scenario = choice;
        window.scenario_status.clear();
        if let Some(id) = window.selected_scenario.clone() {
            if let Some(def) = window.scenarios.iter().find(|scenario| scenario.id == id) {
                window.scenario = def.name.clone();
                if let Some(level) = def.level.as_deref().and_then(level_from_name) {
                    window.level = level;
                }
            }
        } else {
            window.scenario = i18n::tr("simulate.scenario_default");
        }
        rerun = true;
    }
    if new_scenario {
        let name = if window.scenario.trim().is_empty() { "Scenario".to_string() } else { window.scenario.trim().to_string() };
        match engine.define_bpmn_scenario(&json!({"name": name})) {
            Ok(stored) => {
                let saved: Value = serde_json::from_str(&stored).unwrap_or(Value::Null);
                let saved_name = saved["name"].as_str().unwrap_or(&name).to_string();
                if let Some(id) = saved["id"].as_str() {
                    window.selected_scenario = Some(id.to_string());
                }
                window.scenario = saved_name.clone();
                window.scenario_status = i18n::trf("simulate.scenario_saved", &[("name", &saved_name)]);
                rerun = true;
            }
            Err(error) => window.scenario_status = i18n::engine(&error),
        }
    }
    if duplicate_scenario {
        if let Some(id) = window.selected_scenario.clone() {
            match engine.duplicate_bpmn_scenario(&id, None) {
                Ok(stored) => {
                    let saved: Value = serde_json::from_str(&stored).unwrap_or(Value::Null);
                    let saved_name = saved["name"].as_str().unwrap_or("").to_string();
                    if let Some(new_id) = saved["id"].as_str() {
                        window.selected_scenario = Some(new_id.to_string());
                    }
                    window.scenario = saved_name.clone();
                    window.scenario_status = i18n::trf("simulate.scenario_saved", &[("name", &saved_name)]);
                    rerun = true;
                }
                Err(error) => window.scenario_status = i18n::engine(&error),
            }
        }
    }
    if delete_scenario {
        if let Some(id) = window.selected_scenario.clone() {
            match engine.remove_bpmn_scenario(&id) {
                Ok(name) => {
                    window.selected_scenario = None;
                    window.scenario = i18n::tr("simulate.scenario_default");
                    window.scenario_status = i18n::trf("simulate.scenario_removed", &[("name", &name)]);
                    rerun = true;
                }
                Err(error) => window.scenario_status = i18n::engine(&error),
            }
        }
    }
    if let Some(def) = selected_def.as_ref() {
        let mut overrides = def.overrides.clone();
        let mut changed = false;
        if let Some((element, row)) = remove_override {
            if let Some(rows) = overrides.get_mut(&element) {
                rows.remove(&row);
                if rows.is_empty() {
                    overrides.remove(&element);
                }
                changed = true;
            }
        } else if add_override {
            let element = window.override_element.trim().to_string();
            let row = window.override_row.trim().to_string();
            if element.is_empty() || row.is_empty() {
                window.scenario_status = i18n::tr("simulate.override_missing").to_string();
            } else {
                overrides.entry(element).or_default().insert(row, window.override_value.clone());
                changed = true;
            }
        }
        if changed {
            let spec = json!({"id": def.id, "name": def.name, "overrides": overrides_json(&overrides)});
            match engine.define_bpmn_scenario(&spec) {
                Ok(_) => {
                    if add_override {
                        window.override_element.clear();
                        window.override_row.clear();
                        window.override_value.clear();
                    }
                    window.selected_scenario = Some(def.id.clone());
                    window.scenario_status = i18n::tr("simulate.scenario_saved_overrides").to_string();
                    rerun = true;
                }
                Err(error) => window.scenario_status = i18n::engine(&error),
            }
        }
    }
    if level_changed || rerun {
        window.refresh(engine, page);
    }
    window.open = open;
    outcome
}

fn csv_field(value: &str) -> String {
    if value.contains(['"', ',', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_row(out: &mut String, fields: &[String]) {
    out.push_str(&fields.iter().map(|field| csv_field(field)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
}

fn stat_fields(stats: Option<&Stats>) -> [String; 6] {
    match stats {
        Some(stats) => [
            stats.count.to_string(),
            fmt_num(stats.min),
            fmt_num(stats.max),
            fmt_num(stats.mean),
            fmt_num(stats.sum),
            fmt_num(stats.std_dev),
        ],
        None => std::array::from_fn(|_| String::new()),
    }
}

/// The results of `run` as CSV text (CRLF lines), for the Export CSV button; None when the run has no results.
fn time_csv_rows(out: &mut String, results: &Level2Results, page_name: &str, scenario: &str, seed: u64, level: &str) {
    let strings = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect::<Vec<String>>();
    let throughput = stat_fields(results.throughput.as_ref());
    csv_row(
        out,
        &strings(&[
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
        ]),
    );
    csv_row(
        out,
        &[
            page_name.to_string(),
            scenario.to_string(),
            level.to_string(),
            seed.to_string(),
            results.trigger_tokens.to_string(),
            results.finished_tokens.to_string(),
            results.unfinished_tokens.to_string(),
            results.all_finished.to_string(),
            throughput[0].clone(),
            throughput[1].clone(),
            throughput[2].clone(),
            throughput[3].clone(),
            throughput[4].clone(),
            results.makespan.map(fmt_num).unwrap_or_default(),
            throughput[5].clone(),
            fmt_num(results.total_wait),
        ],
    );
    out.push_str("\r\n");
    csv_row(out, &strings(&["Activities"]));
    csv_row(
        out,
        &strings(&[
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
        ]),
    );
    for activity in &results.activities {
        let mut row = vec![activity.id.clone(), activity.name.clone().unwrap_or_default(), activity.kind.to_string(), activity.tokens.to_string()];
        row.extend(stat_fields(activity.wait.as_ref()));
        row.extend(stat_fields(activity.service.as_ref()));
        row.extend(stat_fields(activity.throughput.as_ref()));
        csv_row(out, &row);
    }
    out.push_str("\r\n");
}

pub(crate) fn results_csv(run: &SimulationRun, page_name: &str, scenario: &str) -> Option<String> {
    let results = run.results.as_ref()?;
    let mut out = String::new();
    let strings = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect::<Vec<String>>();
    match results {
        SimulationResults::Validation(results) => {
            csv_row(
                &mut out,
                &strings(&["Page", "Scenario", "Level", "Seed", "Trigger tokens", "Finished tokens", "Unfinished tokens", "All finished"]),
            );
            csv_row(
                &mut out,
                &[
                    page_name.to_string(),
                    scenario.to_string(),
                    "validation".to_string(),
                    run.seed.to_string(),
                    results.trigger_tokens.to_string(),
                    results.finished_tokens.to_string(),
                    results.unfinished_tokens.to_string(),
                    results.all_finished.to_string(),
                ],
            );
            out.push_str("\r\n");
            csv_row(&mut out, &strings(&["Activities"]));
            csv_row(&mut out, &strings(&["Activity", "Name", "Type", "Tokens"]));
            for activity in &results.activities {
                csv_row(
                    &mut out,
                    &[activity.id.clone(), activity.name.clone().unwrap_or_default(), activity.kind.to_string(), activity.tokens.to_string()],
                );
            }
            out.push_str("\r\n");
        }
        SimulationResults::Time(results) => time_csv_rows(&mut out, results, page_name, scenario, run.seed, "time"),
        results @ (SimulationResults::Resources(_) | SimulationResults::Calendars(_)) => {
            let (level, results) = match results {
                SimulationResults::Resources(results) => ("resources", results),
                SimulationResults::Calendars(results) => ("calendars", results),
                _ => unreachable!("only the resource and calendar results carry resources"),
            };
            time_csv_rows(&mut out, &results.time, page_name, scenario, run.seed, level);
            let strings = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect::<Vec<String>>();
            csv_row(&mut out, &strings(&["Resources"]));
            csv_row(
                &mut out,
                &strings(&[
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
                ]),
            );
            for resource in &results.resources {
                let mut row = vec![
                    resource.id.clone(),
                    resource.name.clone(),
                    resource.capacity.to_string(),
                    fmt_num(resource.available_time),
                    fmt_num(resource.busy_time),
                    fmt_num(resource.idle_time),
                    format!("{}%", fmt_num(resource.utilization)),
                    resource.acquisitions.to_string(),
                ];
                row.extend(stat_fields(resource.wait.as_ref()));
                row.extend([
                    fmt_num(resource.fixed_cost),
                    fmt_num(resource.hourly_cost),
                    fmt_num(resource.unit_cost),
                    fmt_num(resource.total_cost),
                    resource.bottleneck_rank.map(|rank| rank.to_string()).unwrap_or_default(),
                    resource.activities.join("; "),
                    resource.calendar.clone().unwrap_or_default(),
                ]);
                csv_row(&mut out, &row);
            }
            out.push_str("\r\n");
            csv_row(&mut out, &strings(&["Costs"]));
            csv_row(&mut out, &strings(&["Activity fixed", "Resource fixed", "Resource unit", "Total fixed", "Total unit", "Total"]));
            csv_row(
                &mut out,
                &[
                    fmt_num(results.costs.activity_fixed_cost),
                    fmt_num(results.costs.resource_fixed_cost),
                    fmt_num(results.costs.resource_unit_cost),
                    fmt_num(results.costs.total_fixed_cost),
                    fmt_num(results.costs.total_unit_cost),
                    fmt_num(results.costs.total_cost),
                ],
            );
            out.push_str("\r\n");
        }
    }
    let (flows, end_events, stuck) = match results {
        SimulationResults::Validation(results) => (&results.flows, &results.end_events, &results.stuck),
        SimulationResults::Time(results) => (&results.flows, &results.end_events, &results.stuck),
        SimulationResults::Resources(results) | SimulationResults::Calendars(results) => {
            (&results.time.flows, &results.time.end_events, &results.time.stuck)
        }
    };
    csv_row(&mut out, &strings(&["Sequence flows"]));
    csv_row(&mut out, &strings(&["Flow", "Name", "Source", "Target", "Tokens"]));
    for flow in flows {
        csv_row(
            &mut out,
            &[flow.id.clone(), flow.name.clone().unwrap_or_default(), flow.source.clone(), flow.target.clone(), flow.tokens.to_string()],
        );
    }
    out.push_str("\r\n");
    csv_row(&mut out, &strings(&["End events"]));
    csv_row(&mut out, &strings(&["End event", "Name", "Tokens"]));
    for end in end_events {
        csv_row(&mut out, &[end.id.clone(), end.name.clone().unwrap_or_default(), end.tokens.to_string()]);
    }
    if !stuck.is_empty() {
        out.push_str("\r\n");
        csv_row(&mut out, &strings(&["Unfinished tokens"]));
        csv_row(&mut out, &strings(&["Element", "Name", "Tokens", "Reason"]));
        for item in stuck {
            csv_row(&mut out, &[item.element.clone(), item.name.clone().unwrap_or_default(), item.tokens.to_string(), item.reason.to_string()]);
        }
    }
    let notes: Vec<&SimulationIssue> = run.issues.iter().filter(|issue| issue.severity != "error").collect();
    if !notes.is_empty() {
        out.push_str("\r\n");
        csv_row(&mut out, &strings(&["Notes"]));
        csv_row(&mut out, &strings(&["Severity", "Rule", "Message", "Shape"]));
        for note in notes {
            csv_row(&mut out, &[note.severity.to_string(), note.rule.to_string(), note.message.clone(), note.shape.clone().unwrap_or_default()]);
        }
    }
    Some(out)
}
