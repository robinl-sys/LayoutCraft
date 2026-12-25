//! Engine glue for named BPMN simulation calendars (`bpmn_calendars.rs`, docs/102-simulation-calendar-definitions.md).

use serde_json::Value;

use crate::bpmn_calendars::{CalendarDef, CalendarsPage};
use crate::bpmn_docs::BpmnMeta;
use crate::Engine;

fn next_id(meta: &BpmnMeta) -> String {
    let mut number = 1;
    loop {
        let id = format!("cal_{number}");
        if meta.calendars.iter().all(|def| def.id != id) {
            return id;
        }
        number += 1;
    }
}

fn find_calendar<'a>(meta: &'a BpmnMeta, key: &str) -> Option<&'a CalendarDef> {
    meta.calendars.iter().find(|def| def.id == key || def.name.eq_ignore_ascii_case(key.trim()))
}

impl Engine {
    /// The model's named calendars and default calendar.
    pub fn bpmn_calendars_page(&self) -> CalendarsPage {
        let meta = self.bpmn_meta();
        CalendarsPage { definitions: meta.calendars, default_calendar: meta.default_calendar }
    }

    /// The named calendars as JSON (`{definitions, defaultCalendar}`).
    pub fn bpmn_calendars_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.bpmn_calendars_page()).map_err(|error| error.to_string())
    }

    /// Add a calendar definition or update one with `id`: `name`, optional `description`, and `availability` text.
    /// Names are unique without case. Returns the stored definition as JSON; ONE undo step.
    pub fn define_bpmn_calendar(&mut self, spec: &Value) -> Result<String, String> {
        spec.as_object().ok_or("the calendar definition must be a JSON object")?;
        let mut meta = self.bpmn_meta();
        let wanted_id = spec.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).map(str::to_string);
        let existing = wanted_id.as_deref().and_then(|id| meta.calendars.iter().find(|def| def.id == id)).cloned();
        let def = CalendarDef::from_spec(spec, existing.as_ref(), || next_id(&meta))?;
        if let Some(other) = meta.calendars.iter().find(|other| other.id != def.id && other.name.eq_ignore_ascii_case(def.name.trim())) {
            return Err(format!("the calendar name \"{}\" is already used by \"{}\"", def.name.trim(), other.name.trim()));
        }
        let same = existing.as_ref().is_some_and(|old| *old == def);
        if same {
            return Ok(serde_json::to_string(&def).map_err(|error| error.to_string())?);
        }
        if let Some(old) = existing {
            if old.name != def.name {
                for performer in &mut meta.performers {
                    if let Some(reference) = performer.calendar.as_deref() {
                        if reference != old.id && reference.eq_ignore_ascii_case(old.name.trim()) {
                            performer.calendar = Some(def.name.clone());
                        }
                    }
                }
            }
            if let Some(slot) = meta.calendars.iter_mut().find(|slot| slot.id == old.id) {
                *slot = def.clone();
            }
        } else {
            meta.calendars.push(def.clone());
        }
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(serde_json::to_string(&def).map_err(|error| error.to_string())?)
    }

    /// Remove a calendar definition by id or name: clears it as default and clears performer calendar references that name it.
    /// ONE undo step. Returns the removed calendar's name.
    pub fn remove_bpmn_calendar(&mut self, key: &str) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let def = find_calendar(&meta, key).cloned().ok_or_else(|| format!("no calendar \"{key}\""))?;
        meta.calendars.retain(|item| item.id != def.id);
        if meta.default_calendar.as_deref() == Some(def.id.as_str()) {
            meta.default_calendar = None;
        }
        for performer in &mut meta.performers {
            if let Some(reference) = performer.calendar.as_deref() {
                if reference == def.id || reference.eq_ignore_ascii_case(def.name.trim()) {
                    performer.calendar = None;
                }
            }
        }
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(def.name)
    }

    /// Set the default calendar by id or name; an empty key clears it (performers with a blank calendar fall back to 24/7 when none
    /// is set). ONE undo step; a refused call changes nothing.
    pub fn set_bpmn_default_calendar(&mut self, key: &str) -> Result<(), String> {
        let mut meta = self.bpmn_meta();
        let key = key.trim();
        let wanted = if key.is_empty() {
            None
        } else {
            let def = find_calendar(&meta, key).ok_or_else(|| format!("no calendar \"{key}\""))?;
            Some(def.id.clone())
        };
        if meta.default_calendar == wanted {
            return Ok(());
        }
        meta.default_calendar = wanted;
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)
    }
}
