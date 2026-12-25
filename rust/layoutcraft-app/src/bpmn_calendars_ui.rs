//! Process > Calendars (`docs/102-simulation-calendar-definitions.md`, `docs/103-calendar-editor-window.md`): the named simulation
//! calendar definitions, the default calendar and the resource calendar matrix. The engine does the work; this window shows
//! `Engine::bpmn_calendars_page` and `Engine::bpmn_performers_page` and sends calendar or performer calendar calls.

use eframe::egui;
use layoutcraft_engine::bpmn_calendars::{CalendarDef, CalendarsPage};
use layoutcraft_engine::bpmn_performers::PerformerDef;
use layoutcraft_engine::Engine;
use serde_json::{json, Map, Value};

use crate::i18n;

#[derive(Clone, Debug)]
pub(crate) struct CalendarForm {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) availability: String,
}

impl CalendarForm {
    fn from_def(def: &CalendarDef) -> Self {
        Self { id: Some(def.id.clone()), name: def.name.clone(), description: def.description.clone(), availability: def.availability.clone() }
    }

    fn empty() -> Self {
        Self { id: None, name: String::new(), description: String::new(), availability: String::new() }
    }
}

#[derive(Default)]
pub(crate) struct BpmnCalendarsWindow {
    pub open: bool,
    page: Option<usize>,
    revision: Option<String>,
    snapshot: Option<CalendarsPage>,
    performers: Vec<PerformerDef>,
    /// Performer id and the calendar id (or blank, or existing custom text) chosen in the matrix.
    pub(crate) performer_drafts: Vec<(String, String)>,
    pub(crate) selected_calendar: Option<String>,
    pub(crate) calendar_form: Option<CalendarForm>,
    failure: Option<String>,
    status: String,
}

pub(crate) struct Outcome {
    pub changed: bool,
}

fn canonical_calendar(value: &str, definitions: &[CalendarDef]) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        String::new()
    } else if let Some(def) = definitions.iter().find(|def| def.id == trimmed || def.name.eq_ignore_ascii_case(trimmed)) {
        def.id.clone()
    } else {
        trimmed.to_string()
    }
}

fn blank_label(default_name: Option<&str>) -> String {
    match default_name {
        Some(name) => i18n::trf("bpmncalendars.blank_uses_default", &[("name", name)]),
        None => i18n::tr("bpmncalendars.blank_247"),
    }
}

impl BpmnCalendarsWindow {
    fn load(&mut self, engine: &Engine, page: usize) {
        self.page = Some(page);
        self.revision = engine.revision();
        self.selected_calendar = None;
        self.calendar_form = None;
        let calendars = engine.bpmn_calendars_page();
        let performers = engine.bpmn_performers_page(page).map(|page| page.definitions).unwrap_or_default();
        self.performer_drafts = performers
            .iter()
            .map(|def| (def.id.clone(), canonical_calendar(def.calendar.as_deref().unwrap_or(""), &calendars.definitions)))
            .collect();
        self.performers = performers;
        self.snapshot = Some(calendars);
        self.failure = None;
    }

    fn restore_selection(&mut self, selected: Option<&str>) {
        if let Some(id) = selected {
            if let Some(def) = self.snapshot.as_ref().and_then(|snapshot| snapshot.definitions.iter().find(|def| def.id == id)) {
                self.selected_calendar = Some(def.id.clone());
                self.calendar_form = Some(CalendarForm::from_def(def));
            }
        }
    }
}

/// Draws the Process > Calendars window. Returns whether the drawing changed.
pub(crate) fn show(ctx: &egui::Context, window: &mut BpmnCalendarsWindow, engine: &mut Engine, page: usize) -> Outcome {
    let mut outcome = Outcome { changed: false };
    if !window.open {
        return outcome;
    }
    let revision = engine.revision();
    if window.page != Some(page) || window.revision != revision {
        window.status.clear();
        window.load(engine, page);
    }
    let mut open = true;
    let mut new_calendar = false;
    let mut remove_calendar = false;
    let mut save_calendar = false;
    let mut save_assignments = false;
    let mut default_change: Option<bool> = None;
    let snapshot = window.snapshot.clone();
    let performers = window.performers.clone();
    egui::Window::new(i18n::tr("bpmncalendars.title")).open(&mut open).collapsible(false).default_width(680.0).default_height(580.0).show(ctx, |ui| {
        let Some(snapshot) = snapshot.as_ref() else {
            if let Some(failure) = &window.failure {
                ui.label(egui::RichText::new(failure).weak());
            }
            return;
        };
        let defs = snapshot.definitions.clone();
        let default_name = snapshot.default_calendar.as_ref().and_then(|id| defs.iter().find(|def| &def.id == id)).map(|def| def.name.clone());
        ui.label(i18n::tr("bpmncalendars.note"));
        if let Some(name) = &default_name {
            ui.label(i18n::trf("bpmncalendars.default_current", &[("name", name)]));
        } else {
            ui.label(i18n::tr("bpmncalendars.default_none"));
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr("bpmncalendars.definitions_heading")).strong());
        ui.horizontal(|ui| {
            if ui.button(i18n::tr("bpmncalendars.new")).clicked() {
                new_calendar = true;
            }
            if ui.add_enabled(window.selected_calendar.is_some(), egui::Button::new(i18n::tr("bpmncalendars.delete"))).clicked() {
                remove_calendar = true;
            }
        });
        if defs.is_empty() {
            ui.label(i18n::tr("bpmncalendars.no_definitions"));
        }
        egui::ScrollArea::vertical().id_salt("bpmncalendars-defs").max_height(110.0).show(ui, |ui| {
            for def in &defs {
                let selected = window.selected_calendar.as_deref() == Some(def.id.as_str());
                let label = if default_name.as_deref() == Some(def.name.as_str()) {
                    format!("{} — {} ({})", def.name, def.availability, i18n::tr("bpmncalendars.default_tag"))
                } else {
                    format!("{} — {}", def.name, def.availability)
                };
                if ui.selectable_label(selected, label).clicked() {
                    window.selected_calendar = Some(def.id.clone());
                    window.calendar_form = Some(CalendarForm::from_def(def));
                }
            }
        });
        if let Some(form) = window.calendar_form.as_mut() {
            ui.separator();
            egui::Grid::new("bpmncalendars-form").num_columns(2).show(ui, |ui| {
                ui.label(i18n::tr("bpmncalendars.name"));
                ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(360.0));
                ui.end_row();
                ui.label(i18n::tr("bpmncalendars.description"));
                ui.add(egui::TextEdit::multiline(&mut form.description).desired_rows(2).desired_width(360.0));
                ui.end_row();
                ui.label(i18n::tr("bpmncalendars.availability"));
                ui.add(
                    egui::TextEdit::singleline(&mut form.availability)
                        .desired_width(360.0)
                        .hint_text(i18n::tr("bpmncalendars.availability_hint")),
                );
                ui.end_row();
            });
            let mut is_default = form.id.as_deref().is_some() && form.id == snapshot.default_calendar;
            if ui
                .add_enabled(form.id.is_some(), egui::Checkbox::new(&mut is_default, i18n::tr("bpmncalendars.default_checkbox")))
                .on_disabled_hover_text(i18n::tr("bpmncalendars.default_first"))
                .changed()
            {
                default_change = Some(is_default);
            }
            if ui.button(i18n::tr("bpmncalendars.save")).clicked() {
                save_calendar = true;
            }
        }
        ui.separator();
        ui.label(egui::RichText::new(i18n::tr("bpmncalendars.performers_heading")).strong());
        if performers.is_empty() {
            ui.label(i18n::tr("bpmncalendars.no_performers"));
        } else {
            egui::Grid::new("bpmncalendars-performers").num_columns(2).striped(true).show(ui, |ui| {
                for performer in &performers {
                    ui.label(performer.name.trim());
                    if let Some((_, draft)) = window.performer_drafts.iter_mut().find(|(id, _)| id == &performer.id) {
                        let selected_text = if draft.trim().is_empty() {
                            blank_label(default_name.as_deref())
                        } else if let Some(def) = defs.iter().find(|def| def.id == *draft || def.name.eq_ignore_ascii_case(draft.trim())) {
                            def.name.clone()
                        } else {
                            i18n::trf("bpmncalendars.custom_calendar", &[("text", draft.as_str())])
                        };
                        egui::ComboBox::from_id_salt(format!("bpmncalendars-performer-{}", performer.id))
                            .selected_text(selected_text)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(draft, String::new(), blank_label(default_name.as_deref()));
                                for def in &defs {
                                    ui.selectable_value(draft, def.id.clone(), def.name.clone());
                                }
                            });
                    }
                    ui.end_row();
                }
            });
            if ui.button(i18n::tr("bpmncalendars.save_assignments")).clicked() {
                save_assignments = true;
            }
        }
        if !window.status.is_empty() {
            ui.label(window.status.as_str());
        }
    });
    window.open = open;
    if new_calendar {
        window.selected_calendar = None;
        window.calendar_form = Some(CalendarForm::empty());
        return outcome;
    }
    if remove_calendar {
        if let Some(id) = window.selected_calendar.clone() {
            match engine.remove_bpmn_calendar(&id) {
                Ok(name) => {
                    outcome.changed = true;
                    window.load(engine, page);
                    window.status = i18n::trf("bpmncalendars.removed", &[("name", &name)]);
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
        return outcome;
    }
    if let Some(want_default) = default_change {
        let Some(id) = window.calendar_form.as_ref().and_then(|form| form.id.clone()) else { return outcome };
        let result = if want_default { engine.set_bpmn_default_calendar(&id) } else { engine.set_bpmn_default_calendar("") };
        match result {
            Ok(()) => {
                outcome.changed = true;
                let selected = window.selected_calendar.clone();
                window.load(engine, page);
                window.restore_selection(selected.as_deref());
                window.status = i18n::tr("bpmncalendars.saved");
            }
            Err(error) => window.status = i18n::engine(&error),
        }
        return outcome;
    }
    if save_calendar {
        if let Some(form) = window.calendar_form.clone() {
            let mut spec = Map::new();
            if let Some(id) = &form.id {
                spec.insert("id".into(), json!(id));
            }
            spec.insert("name".into(), json!(form.name));
            spec.insert("description".into(), json!(form.description));
            spec.insert("availability".into(), json!(form.availability));
            match engine.define_bpmn_calendar(&Value::Object(spec)) {
                Ok(stored) => {
                    outcome.changed = true;
                    let saved: Value = serde_json::from_str(&stored).unwrap_or(Value::Null);
                    let id = saved["id"].as_str().map(str::to_string);
                    let name = saved["name"].as_str().unwrap_or("").to_string();
                    window.load(engine, page);
                    window.restore_selection(id.as_deref());
                    window.status = i18n::trf("bpmncalendars.definition_saved", &[("name", &name)]);
                }
                Err(error) => window.status = i18n::engine(&error),
            }
        }
        return outcome;
    }
    if save_assignments {
        let Some(snapshot) = snapshot.as_ref() else { return outcome };
        let mut assignments: Vec<(String, Option<String>)> = Vec::new();
        for (id, draft) in &window.performer_drafts {
            let original = performers
                .iter()
                .find(|performer| performer.id == *id)
                .map(|performer| canonical_calendar(performer.calendar.as_deref().unwrap_or(""), &snapshot.definitions))
                .unwrap_or_default();
            if *draft != original {
                assignments.push((id.clone(), if draft.trim().is_empty() { None } else { Some(draft.clone()) }));
            }
        }
        if assignments.is_empty() {
            window.status = i18n::tr("bpmncalendars.no_changes");
            return outcome;
        }
        match engine.set_bpmn_performer_calendars(&assignments) {
            Ok(()) => {
                outcome.changed = true;
                let selected = window.selected_calendar.clone();
                window.load(engine, page);
                window.restore_selection(selected.as_deref());
                window.status = i18n::tr("bpmncalendars.saved");
            }
            Err(error) => window.status = i18n::engine(&error),
        }
    }
    outcome
}
