//! Process > Performers (`docs/84-bpmn-performers.md`, BP-79): the BPMN performer/resource definitions, the performers assigned to
//! processes (pools) and to the selected activity, and the default simulation resources view. The engine does the work; this window
//! shows `Engine::bpmn_performers_page` and sends definition or assignment calls.

use eframe::egui;
use layoutcraft_engine::bpmn_performers::{PerformerKind, PerformersPage};
use layoutcraft_engine::Engine;
use serde_json::{json, Map, Value};

use crate::i18n;

#[derive(Clone, Debug)]
pub(crate) struct PerformerForm {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) kind: PerformerKind,
    pub(crate) description: String,
    pub(crate) resource_count: String,
    pub(crate) resource_fixed_cost: String,
    pub(crate) resource_hourly_cost: String,
    pub(crate) calendar: String,
}

fn opt_num(value: Option<f64>) -> String {
    value.map(|value| if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value}") }).unwrap_or_default()
}

impl PerformerForm {
    fn from_def(def: &layoutcraft_engine::bpmn_performers::PerformerDef) -> Self {
        Self {
            id: Some(def.id.clone()),
            name: def.name.clone(),
            kind: def.kind,
            description: def.description.clone(),
            resource_count: def.resource_count.map(|count| count.to_string()).unwrap_or_default(),
            resource_fixed_cost: opt_num(def.resource_fixed_cost),
            resource_hourly_cost: opt_num(def.resource_hourly_cost),
            calendar: def.calendar.clone().unwrap_or_default(),
        }
    }
}

#[derive(Default)]
pub(crate) struct BpmnPerformersWindow {
    pub open: bool,
    page: Option<usize>,
    revision: Option<String>,
    shape: Option<String>,
    snapshot: Option<PerformersPage>,
    failure: Option<String>,
    status: String,
    pub(crate) def_form: Option<PerformerForm>,
    pub(crate) selected_def: Option<String>,
    pub(crate) process: usize,
    pub(crate) process_draft: Vec<String>,
    pub(crate) element_draft: Vec<String>,
}

pub(crate) struct Outcome {
    pub changed: bool,
}

impl BpmnPerformersWindow {
    fn load(&mut self, engine: &Engine, page: usize, selected: Option<&str>) {
        self.page = Some(page);
        self.revision = engine.revision();
        self.shape = selected.map(str::to_string);
        self.def_form = None;
        self.selected_def = None;
        match engine.bpmn_performers_page(page) {
            Ok(snapshot) => {
                if self.process >= snapshot.processes.len() {
                    self.process = 0;
                }
                self.process_draft = snapshot.processes.get(self.process).map(|process| process.performers.clone()).unwrap_or_default();
                self.element_draft = selected
                    .and_then(|shape| snapshot.elements.iter().find(|element| element.shape.as_deref() == Some(shape)))
                    .filter(|element| element.activity)
                    .map(|element| element.performers.clone())
                    .unwrap_or_default();
                self.snapshot = Some(snapshot);
                self.failure = None;
            }
            Err(error) => {
                self.snapshot = None;
                self.failure = Some(i18n::engine(&error));
                self.process_draft.clear();
                self.element_draft.clear();
            }
        }
    }
}

fn kind_word(kind: PerformerKind) -> String {
    i18n::tr(match kind {
        PerformerKind::Role => "bpmnperformers.role",
        PerformerKind::Entity => "bpmnperformers.entity",
    })
}

fn performer_label(def: &layoutcraft_engine::bpmn_performers::PerformerDef) -> String {
    format!("{} ({})", def.name.trim(), kind_word(def.kind))
}

fn toggle(ids: &mut Vec<String>, id: &str, on: bool) {
    if on {
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    } else {
        ids.retain(|known| known != id);
    }
}

fn checked(ui: &mut egui::Ui, ids: &mut Vec<String>, def: &layoutcraft_engine::bpmn_performers::PerformerDef) -> bool {
    let mut on = ids.iter().any(|known| known == &def.id);
    if ui.checkbox(&mut on, performer_label(def)).changed() {
        toggle(ids, &def.id, on);
        true
    } else {
        false
    }
}

/// Draws the Process > Performers window. Returns whether the drawing changed.
pub(crate) fn show(ctx: &egui::Context, window: &mut BpmnPerformersWindow, engine: &mut Engine, page: usize, selected: Option<&str>) -> Outcome {
    let mut outcome = Outcome { changed: false };
    if !window.open {
        return outcome;
    }
    let revision = engine.revision();
    if window.page != Some(page) || window.shape.as_deref() != selected || window.revision != revision {
        window.status.clear();
        window.load(engine, page, selected);
    }
    let mut open = true;
    let mut new_performer = false;
    let mut remove_performer = false;
    let mut move_performer: Option<i32> = None;
    let mut save_performer = false;
    let mut save_assignments = false;
    let snapshot = window.snapshot.clone();
    egui::Window::new(i18n::tr("bpmnperformers.title")).open(&mut open).collapsible(false).default_width(600.0).default_height(520.0).show(ctx, |ui| {
        let Some(snapshot) = snapshot.as_ref() else {
            if let Some(failure) = &window.failure {
                ui.label(egui::RichText::new(failure).weak());
            } else {
                ui.label(i18n::tr("bpmnperformers.select_activity"));
            }
            return;
        };
        let defs = snapshot.definitions.clone();
        ui.label(egui::RichText::new(i18n::tr("bpmnperformers.definitions_heading")).strong());
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("bpmnperformers.new")).clicked() {
                new_performer = true;
            }
            if ui.add_enabled(window.selected_def.is_some(), egui::Button::new(i18n::tr("bpmnperformers.remove"))).clicked() {
                remove_performer = true;
            }
            if ui.add_enabled(window.selected_def.is_some(), egui::Button::new(i18n::tr("bpmnperformers.move_up"))).clicked() {
                move_performer = Some(-1);
            }
            if ui.add_enabled(window.selected_def.is_some(), egui::Button::new(i18n::tr("bpmnperformers.move_down"))).clicked() {
                move_performer = Some(1);
            }
        });
        if defs.is_empty() {
            ui.label(i18n::tr("bpmnperformers.no_definitions"));
        }
        egui::ScrollArea::vertical().id_salt("bpmnperformers-defs").max_height(110.0).show(ui, |ui| {
            for def in &defs {
                let selected = window.selected_def.as_deref() == Some(def.id.as_str());
                if ui.selectable_label(selected, performer_label(def)).clicked() {
                    window.selected_def = Some(def.id.clone());
                    window.def_form = Some(PerformerForm::from_def(def));
                }
            }
        });
        if let Some(form) = window.def_form.as_mut() {
            ui.separator();
            egui::Grid::new("bpmnperformers-form").num_columns(2).show(ui, |ui| {
                ui.label(i18n::tr("bpmnperformers.name"));
                ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(300.0));
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.kind"));
                egui::ComboBox::from_id_salt("bpmnperformers-kind").selected_text(kind_word(form.kind)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut form.kind, PerformerKind::Role, i18n::tr("bpmnperformers.role"));
                    ui.selectable_value(&mut form.kind, PerformerKind::Entity, i18n::tr("bpmnperformers.entity"));
                });
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.description_label"));
                ui.add(egui::TextEdit::multiline(&mut form.description).desired_rows(2).desired_width(300.0));
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.resource_count"));
                ui.add(egui::TextEdit::singleline(&mut form.resource_count).desired_width(120.0));
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.resource_fixed_cost"));
                ui.add(egui::TextEdit::singleline(&mut form.resource_fixed_cost).desired_width(120.0));
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.resource_hourly_cost"));
                ui.add(egui::TextEdit::singleline(&mut form.resource_hourly_cost).desired_width(120.0));
                ui.end_row();
                ui.label(i18n::tr("bpmnperformers.calendar"));
                ui.add(egui::TextEdit::singleline(&mut form.calendar).desired_width(300.0).hint_text(i18n::tr("bpmnperformers.calendar_hint")));
                ui.end_row();
            });
            if ui.button(i18n::tr("bpmnperformers.save_performer")).clicked() {
                save_performer = true;
            }
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr("bpmnperformers.processes_heading")).strong());
        if snapshot.processes.is_empty() {
            ui.label(i18n::tr("bpmnperformers.no_process"));
        } else {
            let current = snapshot.processes.get(window.process).map(|process| {
                if process.name.trim().is_empty() {
                    process.id.clone()
                } else {
                    process.name.clone()
                }
            }).unwrap_or_default();
            let mut changed = false;
            egui::ComboBox::from_id_salt("bpmnperformers-process").selected_text(current).show_ui(ui, |ui| {
                for (index, process) in snapshot.processes.iter().enumerate() {
                    let label = if process.name.trim().is_empty() { process.id.clone() } else { format!("{} ({})", process.name, process.id) };
                    if ui.selectable_value(&mut window.process, index, label).changed() {
                        changed = true;
                    }
                }
            });
            if changed {
                window.process_draft = snapshot.processes.get(window.process).map(|process| process.performers.clone()).unwrap_or_default();
            }
            ui.label(i18n::tr("bpmnperformers.process_performers"));
            if defs.is_empty() {
                ui.label(i18n::tr("bpmnperformers.no_definitions"));
            }
            for def in &defs {
                checked(ui, &mut window.process_draft, def);
            }
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr("bpmnperformers.element_heading")).strong());
        let element = selected.and_then(|shape| snapshot.elements.iter().find(|element| element.shape.as_deref() == Some(shape)));
        match element {
            Some(element) if element.activity => {
                ui.label(format!("{} ({})", if element.name.trim().is_empty() { &element.id } else { &element.name }, element.kind));
                ui.label(i18n::tr("bpmnperformers.element_performers"));
                if defs.is_empty() {
                    ui.label(i18n::tr("bpmnperformers.no_definitions"));
                }
                for def in &defs {
                    checked(ui, &mut window.element_draft, def);
                }
            }
            Some(element) => {
                ui.label(i18n::trf("bpmnperformers.not_activity", &[("type", &element.kind)]));
            }
            None => {
                ui.label(i18n::tr("bpmnperformers.select_activity"));
            }
        }
        ui.separator();
        if ui.button(i18n::tr("bpmnperformers.save_assignments")).clicked() {
            save_assignments = true;
        }
        if !window.status.is_empty() {
            ui.label(window.status.as_str());
        }
        if !snapshot.default_resources.is_empty() {
            let names: Vec<String> = snapshot.default_resources.iter().map(performer_label).collect();
            ui.label(egui::RichText::new(i18n::trf("bpmnperformers.default_resources", &[("names", &names.join(", "))])).small().weak());
        }
    });
    window.open = open;
    let shape = window.shape.clone();
    if new_performer {
        window.def_form = Some(PerformerForm {
            id: None,
            name: String::new(),
            kind: PerformerKind::Role,
            description: String::new(),
            resource_count: String::new(),
            resource_fixed_cost: String::new(),
            resource_hourly_cost: String::new(),
            calendar: String::new(),
        });
        window.selected_def = None;
        return outcome;
    }
    if let Some(delta) = move_performer {
        if let Some(id) = window.selected_def.clone() {
            match engine.move_bpmn_performer(&id, delta) {
                Ok(()) => {
                    outcome.changed = true;
                    window.load(engine, page, shape.as_deref());
                    window.status = i18n::tr("bpmnperformers.saved");
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
        return outcome;
    }
    if remove_performer {
        if let Some(id) = window.selected_def.clone() {
            match engine.remove_bpmn_performer(&id) {
                Ok(name) => {
                    outcome.changed = true;
                    window.load(engine, page, shape.as_deref());
                    window.status = i18n::trf("bpmnperformers.removed", &[("name", &name)]);
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
        return outcome;
    }
    if save_performer {
        if let Some(form) = window.def_form.clone() {
            let mut spec = Map::new();
            if let Some(id) = &form.id {
                spec.insert("id".into(), json!(id));
            }
            spec.insert("name".into(), json!(form.name));
            spec.insert("kind".into(), json!(form.kind.as_str()));
            spec.insert("description".into(), json!(form.description));
            let optional = |text: &str| if text.trim().is_empty() { Value::Null } else { json!(text.trim()) };
            spec.insert("resourceCount".into(), optional(&form.resource_count));
            spec.insert("resourceFixedCost".into(), optional(&form.resource_fixed_cost));
            spec.insert("resourceHourlyCost".into(), optional(&form.resource_hourly_cost));
            spec.insert("calendar".into(), optional(&form.calendar));
            match engine.define_bpmn_performer(&Value::Object(spec)) {
                Ok(stored) => {
                    outcome.changed = true;
                    let saved: Value = serde_json::from_str(&stored).unwrap_or(Value::Null);
                    window.load(engine, page, shape.as_deref());
                    if let Some(id) = saved["id"].as_str() {
                        window.selected_def = Some(id.to_string());
                        if let Some(saved) = window.snapshot.as_ref().and_then(|snapshot| snapshot.definitions.iter().find(|def| def.id == id)) {
                            window.def_form = Some(PerformerForm::from_def(saved));
                        }
                    }
                    window.status = i18n::trf("bpmnperformers.definition_saved", &[("name", saved["name"].as_str().unwrap_or(""))]);
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
        return outcome;
    }
    if save_assignments {
        let Some(snapshot) = snapshot.as_ref() else { return outcome };
        let Some(shape) = shape.as_deref() else { return outcome };
        let mut edits = Map::new();
        if let Some(process) = snapshot.processes.get(window.process) {
            if process.performers != window.process_draft {
                edits.insert("processId".into(), json!(process.id));
                edits.insert("processPerformers".into(), json!(window.process_draft));
            }
        }
        if let Some(element) = snapshot.elements.iter().find(|element| element.shape.as_deref() == Some(shape)).filter(|element| element.activity) {
            if element.performers != window.element_draft {
                edits.insert("shape".into(), json!(shape));
                edits.insert("elementPerformers".into(), json!(window.element_draft));
            }
        }
        if edits.is_empty() {
            window.status = i18n::tr("bpmnperformers.no_changes");
            return outcome;
        }
        match engine.apply_bpmn_performer_edits(page, &Value::Object(edits)) {
            Ok(()) => {
                outcome.changed = true;
                window.load(engine, page, Some(shape));
                window.status = i18n::tr("bpmnperformers.saved");
            }
            Err(error) => window.status = i18n::engine(&error),
        }
    }
    outcome
}
