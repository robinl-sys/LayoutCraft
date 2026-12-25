//! Process > What-If comparison (`docs/105-what-if-comparison-window.md`): two scenarios (or the base drawing and a scenario) side by side
//! with differing result cells marked. It never changes the drawing; the engine runs both sides through `Engine::compare_scenarios`.

use eframe::egui;
use layoutcraft_engine::bpmn_scenarios::ScenarioDef;
use layoutcraft_engine::simulation::{ComparisonCell, ComparisonSection, ComparisonSide, ScenarioComparison, SimulationLevel, SimulationOptions};
use layoutcraft_engine::Engine;

use crate::i18n;

#[derive(Clone, Debug)]
pub(crate) struct WhatIfWindow {
    pub open: bool,
    page: Option<usize>,
    revision: Option<String>,
    pub(crate) scenarios: Vec<ScenarioDef>,
    pub(crate) left: Option<String>,
    pub(crate) right: Option<String>,
    pub(crate) level: SimulationLevel,
    pub(crate) seed: String,
    pub(crate) comparison: Option<ScenarioComparison>,
    pub(crate) failure: Option<String>,
}

impl Default for WhatIfWindow {
    fn default() -> Self {
        Self {
            open: false,
            page: None,
            revision: None,
            scenarios: Vec::new(),
            left: None,
            right: None,
            level: SimulationLevel::Validation,
            seed: "1".to_string(),
            comparison: None,
            failure: None,
        }
    }
}

impl WhatIfWindow {
    fn load(&mut self, engine: &Engine, page: usize) {
        let first_load = self.page.is_none();
        self.page = Some(page);
        self.revision = engine.revision();
        self.scenarios = engine.bpmn_scenarios_page().definitions;
        if let Some(id) = &self.left {
            if !self.scenarios.iter().any(|scenario| &scenario.id == id) {
                self.left = None;
            }
        }
        if let Some(id) = &self.right {
            if !self.scenarios.iter().any(|scenario| &scenario.id == id) {
                self.right = None;
            }
        }
        if first_load && self.right.is_none() {
            if let Some(first) = self.scenarios.first() {
                self.right = Some(first.id.clone());
            }
        }
        self.comparison = None;
        self.failure = None;
    }
}

fn fmt_value(value: Option<f64>) -> String {
    match value {
        Some(value) if value == 0.0 => "0".to_string(),
        Some(value) => {
            let text = format!("{value:.2}");
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        None => "-".to_string(),
    }
}

fn scenario_choice_label(id: Option<&str>, scenarios: &[ScenarioDef]) -> String {
    match id {
        None => i18n::tr("whatif.base"),
        Some(id) => scenarios.iter().find(|scenario| scenario.id == id).map(|scenario| scenario.name.clone()).unwrap_or_else(|| id.to_string()),
    }
}

fn level_label(level: SimulationLevel) -> String {
    i18n::tr(match level {
        SimulationLevel::Validation => "simulate.level_one",
        SimulationLevel::Time => "simulate.level_two",
        SimulationLevel::Resources => "simulate.level_three",
        SimulationLevel::Calendars => "simulate.level_four",
    })
}

fn side_text(side: &ComparisonSide) -> String {
    let name = side.scenario.clone().unwrap_or_else(|| i18n::tr("whatif.base"));
    i18n::trf(
        "whatif.side",
        &[
            ("name", &name),
            ("level", &level_label(side.level)),
            ("seed", &side.seed.to_string()),
            ("replications", &side.replications.to_string()),
        ],
    )
}

fn cell_element(cell: &ComparisonCell) -> String {
    match (&cell.element, &cell.name) {
        (Some(id), Some(name)) if !name.trim().is_empty() => format!("{} ({id})", name.trim()),
        (Some(id), _) => id.clone(),
        (None, _) => i18n::tr(match cell.section {
            ComparisonSection::Summary => "whatif.section.summary",
            ComparisonSection::Activity => "whatif.section.activity",
            ComparisonSection::Resource => "whatif.section.resource",
        }),
    }
}

fn metric_label(metric: &str) -> String {
    i18n::tr(&format!("whatif.metric.{metric}"))
}

/// Draws the What-If comparison window. It never changes the drawing.
pub(crate) fn show(ctx: &egui::Context, window: &mut WhatIfWindow, engine: &Engine, page: usize) {
    if !window.open {
        return;
    }
    let revision = engine.revision();
    if window.page != Some(page) || window.revision != revision {
        window.load(engine, page);
    }
    let scenarios = window.scenarios.clone();
    let mut open = true;
    let mut compare = false;
    let mut selection_changed = false;
    let mut level_changed = false;
    egui::Window::new(i18n::tr("whatif.title")).open(&mut open).collapsible(false).default_width(820.0).default_height(540.0).show(ctx, |ui| {
        ui.label(i18n::tr("whatif.note"));
        ui.horizontal(|ui| {
            let before = window.level;
            ui.selectable_value(&mut window.level, SimulationLevel::Validation, i18n::tr("simulate.level_one"));
            ui.selectable_value(&mut window.level, SimulationLevel::Time, i18n::tr("simulate.level_two"));
            ui.selectable_value(&mut window.level, SimulationLevel::Resources, i18n::tr("simulate.level_three"));
            ui.selectable_value(&mut window.level, SimulationLevel::Calendars, i18n::tr("simulate.level_four"));
            level_changed = window.level != before;
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(i18n::tr("whatif.left"));
            egui::ComboBox::from_id_salt("whatif-left").selected_text(scenario_choice_label(window.left.as_deref(), &scenarios)).show_ui(ui, |ui| {
                if ui.selectable_value(&mut window.left, None, i18n::tr("whatif.base")).changed() {
                    selection_changed = true;
                }
                for def in &scenarios {
                    if ui.selectable_value(&mut window.left, Some(def.id.clone()), def.name.clone()).changed() {
                        selection_changed = true;
                    }
                }
            });
            ui.label(i18n::tr("whatif.right"));
            egui::ComboBox::from_id_salt("whatif-right").selected_text(scenario_choice_label(window.right.as_deref(), &scenarios)).show_ui(ui, |ui| {
                if ui.selectable_value(&mut window.right, None, i18n::tr("whatif.base")).changed() {
                    selection_changed = true;
                }
                for def in &scenarios {
                    if ui.selectable_value(&mut window.right, Some(def.id.clone()), def.name.clone()).changed() {
                        selection_changed = true;
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            let label = ui.label(i18n::tr("whatif.seed"));
            ui.add(egui::TextEdit::singleline(&mut window.seed).desired_width(100.0)).labelled_by(label.id);
            if ui.button(i18n::tr("whatif.compare")).clicked() {
                compare = true;
            }
        });
        if selection_changed || level_changed {
            window.comparison = None;
            window.failure = None;
        }
        ui.separator();
        if let Some(failure) = &window.failure {
            ui.label(i18n::engine(failure));
            return;
        }
        let Some(comparison) = window.comparison.as_ref() else {
            ui.label(i18n::tr(if scenarios.is_empty() { "whatif.no_scenarios" } else { "whatif.prompt" }));
            return;
        };
        ui.label(i18n::trf("whatif.sides", &[("left", &side_text(&comparison.left)), ("right", &side_text(&comparison.right))]));
        let changed_count = comparison.cells.iter().filter(|cell| cell.changed).count();
        if changed_count == 0 {
            ui.label(i18n::tr("whatif.no_differences"));
        } else {
            ui.label(i18n::trf("whatif.changed_cells", &[("count", &changed_count.to_string())]));
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            egui::Grid::new("whatif-cells").striped(true).show(ui, |ui| {
                ui.strong(i18n::tr("whatif.col.element"));
                ui.strong(i18n::tr("whatif.col.metric"));
                ui.strong(i18n::tr("whatif.col.left"));
                ui.strong(i18n::tr("whatif.col.right"));
                ui.strong(i18n::tr("whatif.col.changed"));
                ui.end_row();
                for cell in &comparison.cells {
                    let element = cell_element(cell);
                    let metric = metric_label(&cell.metric);
                    let left = fmt_value(cell.left);
                    let right = fmt_value(cell.right);
                    let marker = i18n::tr(if cell.changed { "whatif.changed" } else { "whatif.same" });
                    if cell.changed {
                        let color = ui.visuals().error_fg_color;
                        ui.colored_label(color, element);
                        ui.colored_label(color, metric);
                        ui.colored_label(color, left);
                        ui.colored_label(color, right);
                        ui.colored_label(color, marker);
                    } else {
                        ui.label(element);
                        ui.label(metric);
                        ui.label(left);
                        ui.label(right);
                        ui.label(marker);
                    }
                    ui.end_row();
                }
            });
        });
    });
    window.open = open;
    if compare || selection_changed || level_changed {
        let seed = if window.seed.trim().is_empty() {
            Ok(1)
        } else {
            window.seed.trim().parse::<u64>().map_err(|_| i18n::tr("whatif.seed_invalid"))
        };
        match seed {
            Ok(seed) => {
                let mut options = SimulationOptions::validation();
                options.level = window.level;
                options.seed = seed;
                match engine.compare_scenarios(page, window.left.as_deref(), window.right.as_deref(), &options, None) {
                    Ok(comparison) => {
                        window.comparison = Some(comparison);
                        window.failure = None;
                    }
                    Err(error) => {
                        window.comparison = None;
                        window.failure = Some(error);
                    }
                }
            }
            Err(error) => {
                window.comparison = None;
                window.failure = Some(error);
            }
        }
    }
}
