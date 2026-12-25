//! Engine glue for named simulation scenarios (`bpmn_scenarios.rs`, docs/104-simulation-scenarios-replications.md).

use serde_json::Value;

use crate::bpmn_docs::BpmnMeta;
use crate::bpmn_scenarios::{ScenarioDef, ScenariosPage};
use crate::Engine;

fn next_id(meta: &BpmnMeta) -> String {
    let mut number = 1;
    loop {
        let id = format!("scn_{number}");
        if meta.scenarios.iter().all(|def| def.id != id) {
            return id;
        }
        number += 1;
    }
}

fn find_scenario<'a>(meta: &'a BpmnMeta, key: &str) -> Option<&'a ScenarioDef> {
    meta.scenarios.iter().find(|def| def.id == key || def.name.eq_ignore_ascii_case(key.trim()))
}

impl Engine {
    /// The model's named scenarios (model-wide metadata).
    pub fn bpmn_scenarios_page(&self) -> ScenariosPage {
        let meta = self.bpmn_meta();
        ScenariosPage { definitions: meta.scenarios }
    }

    /// The named scenarios as JSON (`{definitions}`).
    pub fn bpmn_scenarios_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.bpmn_scenarios_page()).map_err(|error| error.to_string())
    }

    /// One scenario by id or name.
    pub fn bpmn_scenario(&self, key: &str) -> Result<ScenarioDef, String> {
        find_scenario(&self.bpmn_meta(), key).cloned().ok_or_else(|| format!("no scenario \"{key}\""))
    }

    /// Add a scenario definition or update one with `id`: `name`, optional `description`, `level`, `seed`, `replications` and
    /// `overrides` (`element id -> {SIM_* row -> text}`). Names are unique without case. Returns the stored definition as JSON; ONE undo
    /// step; a refused call changes nothing.
    pub fn define_bpmn_scenario(&mut self, spec: &Value) -> Result<String, String> {
        spec.as_object().ok_or("the scenario definition must be a JSON object")?;
        let mut meta = self.bpmn_meta();
        let wanted_id = spec.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).map(str::to_string);
        let existing = wanted_id.as_deref().and_then(|id| meta.scenarios.iter().find(|def| def.id == id)).cloned();
        let def = ScenarioDef::from_spec(spec, existing.as_ref(), || next_id(&meta))?;
        if let Some(other) = meta.scenarios.iter().find(|other| other.id != def.id && other.name.eq_ignore_ascii_case(def.name.trim())) {
            return Err(format!("the scenario name \"{}\" is already used by \"{}\"", def.name.trim(), other.name.trim()));
        }
        let same = existing.as_ref().is_some_and(|old| *old == def);
        if same {
            return Ok(serde_json::to_string(&def).map_err(|error| error.to_string())?);
        }
        if let Some(old) = existing {
            if let Some(slot) = meta.scenarios.iter_mut().find(|slot| slot.id == old.id) {
                *slot = def.clone();
            }
        } else {
            meta.scenarios.push(def.clone());
        }
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(serde_json::to_string(&def).map_err(|error| error.to_string())?)
    }

    /// Copy a scenario (description, level, seed, replications and overrides) under a new name; when `name` is None the name is
    /// "<name> copy" (numbered when that is taken). Returns the stored new definition as JSON; ONE undo step.
    pub fn duplicate_bpmn_scenario(&mut self, key: &str, name: Option<&str>) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let source = find_scenario(&meta, key).cloned().ok_or_else(|| format!("no scenario \"{key}\""))?;
        let chosen = name.map(str::trim).filter(|name| !name.is_empty());
        let new_name = match chosen {
            Some(name) => {
                if meta.scenarios.iter().any(|def| def.name.eq_ignore_ascii_case(name)) {
                    return Err(format!("the scenario name \"{name}\" is already used"));
                }
                name.to_string()
            }
            None => {
                let base = format!("{} copy", source.name.trim());
                let mut candidate = base.clone();
                let mut number = 2;
                while meta.scenarios.iter().any(|def| def.name.eq_ignore_ascii_case(&candidate)) {
                    candidate = format!("{base} {number}");
                    number += 1;
                }
                candidate
            }
        };
        let id = next_id(&meta);
        let def = ScenarioDef { id, name: new_name, ..source };
        def.validate()?;
        meta.scenarios.push(def.clone());
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(serde_json::to_string(&def).map_err(|error| error.to_string())?)
    }

    /// Remove a scenario definition by id or name; ONE undo step. Returns its name.
    pub fn remove_bpmn_scenario(&mut self, key: &str) -> Result<String, String> {
        let mut meta = self.bpmn_meta();
        let def = find_scenario(&meta, key).cloned().ok_or_else(|| format!("no scenario \"{key}\""))?;
        meta.scenarios.retain(|item| item.id != def.id);
        meta.version = 1;
        self.write_bpmn_meta(&meta, true)?;
        Ok(def.name)
    }
}
