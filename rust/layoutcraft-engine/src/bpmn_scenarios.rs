//! Named simulation scenarios for what-if analysis (docs/104-simulation-scenarios-replications.md).
//!
//! A scenario is stored in the document metadata part beside performers and calendars. It has a unique name, optional description,
//! optional preferred level, seed and replication count, and Shape Data overrides keyed by BPMN element id and `SIM_*` row name. Scenario
//! overrides never change the drawing: a run with a scenario takes the page's rows and replaces (or adds) the overridden values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::simulation::KNOWN_ROWS;

pub const MAX_SCENARIO_NAME: usize = 120;
pub const MAX_SCENARIO_DESCRIPTION: usize = 2000;
pub const MAX_REPLICATIONS: u64 = 10_000;

/// One named scenario: metadata plus Shape Data overrides per BPMN element id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Preferred simulation level: `validation`, `time`, `resources` or `calendars`; None uses the requested level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// Seed for the first run; None uses the requested seed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Number of replications; None uses 1. Runs use seeds `seed, seed + 1, ...`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replications: Option<u64>,
    /// Overrides by BPMN element id (`Shape_...`, `Flow_...` or a BPMN id): element id -> `SIM_*` row name -> value text.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, BTreeMap<String, String>>,
}

impl ScenarioDef {
    pub fn validate(&self) -> Result<(), String> {
        let mut chars = self.id.chars();
        let valid_id = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && self.id.len() <= 128;
        if !valid_id {
            return Err("the scenario id must start with a letter or underscore and use letters, digits, underscore, hyphen or dot, at most 128 characters".to_string());
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_SCENARIO_NAME {
            return Err(format!("the scenario name must be 1 to {MAX_SCENARIO_NAME} characters"));
        }
        if name.chars().any(char::is_control) {
            return Err("the scenario name has a control character".to_string());
        }
        if self.description.chars().count() > MAX_SCENARIO_DESCRIPTION || self.description.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
            return Err(format!("the scenario description may have at most {MAX_SCENARIO_DESCRIPTION} characters and no control characters"));
        }
        if let Some(level) = &self.level {
            if !matches!(level.as_str(), "validation" | "time" | "resources" | "calendars") {
                return Err(format!("the scenario level \"{level}\" is not validation, time, resources or calendars"));
            }
        }
        if let Some(replications) = self.replications {
            if replications == 0 || replications > MAX_REPLICATIONS {
                return Err(format!("the scenario replication count must be from 1 to {MAX_REPLICATIONS}"));
            }
        }
        for (element, rows) in &self.overrides {
            if element.trim().is_empty() {
                return Err("a scenario override needs a BPMN element id".to_string());
            }
            for row in rows.keys() {
                if !KNOWN_ROWS.contains(&row.as_str()) {
                    return Err(format!("the scenario override row \"{row}\" is not a known simulation row"));
                }
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "level": self.level,
            "seed": self.seed,
            "replications": self.replications,
            "overrides": self.overrides,
        })
    }

    fn optional_u64(spec: &Value, key: &str, fallback: Option<u64>) -> Result<Option<u64>, String> {
        match spec.get(key) {
            None => Ok(fallback),
            Some(Value::Null) => Ok(None),
            Some(Value::Number(number)) => number.as_u64().map(Some).ok_or_else(|| format!("{key} must be a whole number, 0 or more")),
            Some(Value::String(text)) if text.trim().is_empty() => Ok(None),
            Some(Value::String(text)) => text.trim().parse::<u64>().map(Some).map_err(|_| format!("{key} must be a whole number, 0 or more")),
            Some(_) => Err(format!("{key} must be a whole number, 0 or more")),
        }
    }

    /// A scenario from JSON (`id` optional for a new one; `name`, optional `description`, `level`, `seed`, `replications`, `overrides`).
    pub fn from_spec(spec: &Value, existing: Option<&ScenarioDef>, next_id: impl FnOnce() -> String) -> Result<Self, String> {
        let text = |key: &str| spec.get(key).and_then(Value::as_str);
        let id = match existing {
            Some(old) => old.id.clone(),
            None => text("id").map(str::trim).filter(|id| !id.is_empty()).map(str::to_string).unwrap_or_else(next_id),
        };
        let name = match text("name") {
            Some(name) => name.trim().to_string(),
            None => existing.map(|old| old.name.clone()).unwrap_or_default(),
        };
        let description = match text("description") {
            Some(description) => description.trim().to_string(),
            None => existing.map(|old| old.description.clone()).unwrap_or_default(),
        };
        let level = match spec.get("level") {
            None => existing.and_then(|old| old.level.clone()),
            Some(Value::Null) => None,
            Some(Value::String(text)) if text.trim().is_empty() => None,
            Some(Value::String(text)) => Some(text.trim().to_ascii_lowercase()),
            Some(_) => return Err("level must be validation, time, resources or calendars".to_string()),
        };
        let seed = Self::optional_u64(spec, "seed", existing.and_then(|old| old.seed))?;
        let replications = Self::optional_u64(spec, "replications", existing.and_then(|old| old.replications))?;
        let overrides = match spec.get("overrides") {
            None => existing.map(|old| old.overrides.clone()).unwrap_or_default(),
            Some(Value::Null) => BTreeMap::new(),
            Some(Value::Object(elements)) => {
                let mut parsed: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
                for (element, rows) in elements {
                    let Some(rows) = rows.as_object() else {
                        return Err(format!("overrides for \"{element}\" must be an object of row names to text values"));
                    };
                    let mut parsed_rows: BTreeMap<String, String> = BTreeMap::new();
                    for (row, value) in rows {
                        let Some(value) = value.as_str() else {
                            return Err(format!("the override \"{element}\" / \"{row}\" must be text"));
                        };
                        parsed_rows.insert(row.clone(), value.to_string());
                    }
                    parsed.insert(element.clone(), parsed_rows);
                }
                parsed
            }
            Some(_) => return Err("overrides must be an object: element id -> {row name: text}".to_string()),
        };
        let def = ScenarioDef { id, name, description, level, seed, replications, overrides };
        def.validate()?;
        Ok(def)
    }
}

/// The model's named scenarios as `get_bpmn_scenarios` lists them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenariosPage {
    pub definitions: Vec<ScenarioDef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_validate_and_parse_from_json() {
        let def = ScenarioDef::from_spec(
            &json!({"name": "Fast", "level": "Time", "seed": 7, "replications": 3, "overrides": {"work": {"SIM_Duration": "5 min"}}}),
            None,
            || "scn_1".into(),
        )
        .unwrap();
        assert_eq!(def.id, "scn_1");
        assert_eq!(def.level.as_deref(), Some("time"));
        assert_eq!(def.seed, Some(7));
        assert_eq!(def.replications, Some(3));
        assert_eq!(def.overrides["work"]["SIM_Duration"], "5 min");
        assert_eq!(def.to_json()["overrides"]["work"]["SIM_Duration"], "5 min");
        assert!(ScenarioDef::from_spec(&json!({"name": "Bad", "level": "speed"}), None, || "scn_2".into()).is_err());
        assert!(ScenarioDef::from_spec(&json!({"name": "Bad", "replications": 0}), None, || "scn_2".into()).is_err());
        assert!(ScenarioDef::from_spec(&json!({"name": "Bad", "overrides": {"work": {"SIM_Speed": "fast"}}}), None, || "scn_2".into()).is_err());
        assert!(ScenarioDef::from_spec(&json!({"name": "Bad", "overrides": {"work": {"SIM_Duration": 5}}}), None, || "scn_2".into()).is_err());
        assert!(ScenarioDef { id: "1 bad".into(), ..def.clone() }.validate().is_err());
        assert_eq!(ScenarioDef::from_spec(&json!({"description": "Changed"}), Some(&def), || unreachable!()).unwrap().id, "scn_1");
    }
}
