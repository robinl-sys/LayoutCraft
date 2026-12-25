//! Named calendar definitions for Level 4 simulation (docs/102-simulation-calendar-definitions.md).
//!
//! A calendar definition is a model-wide named availability text (validated with `layoutcraft_sim::Calendar::parse`) plus a description.
//! Performers may name a calendar definition id or name in their `calendar` setting; blank falls back to the model default calendar;
//! without a default it is available 24/7. Definitions live in the document metadata part and follow the model JSON and `.vsdx`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MAX_CALENDAR_NAME: usize = 120;
pub const MAX_CALENDAR_DESCRIPTION: usize = 2000;

/// One named calendar definition: id, unique name, optional description and availability text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Availability text, for example `Mo-Fr 08:00-17:00; Holidays 2026-12-25`.
    pub availability: String,
}

impl CalendarDef {
    pub fn validate(&self) -> Result<(), String> {
        let mut chars = self.id.chars();
        let valid_id = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && self.id.len() <= 128;
        if !valid_id {
            return Err("the calendar id must start with a letter or underscore and use letters, digits, underscore, hyphen or dot, at most 128 characters".to_string());
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_CALENDAR_NAME {
            return Err(format!("the calendar name must be 1 to {MAX_CALENDAR_NAME} characters"));
        }
        if name.chars().any(char::is_control) {
            return Err("the calendar name has a control character".to_string());
        }
        if self.description.chars().count() > MAX_CALENDAR_DESCRIPTION || self.description.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
            return Err(format!("the calendar description may have at most {MAX_CALENDAR_DESCRIPTION} characters and no control characters"));
        }
        let availability = self.availability.trim();
        if availability.is_empty() {
            return Err("the calendar availability must not be empty; write e.g. Mo-Fr 08:00-17:00".to_string());
        }
        layoutcraft_sim::Calendar::parse(availability).map_err(|error| format!("the calendar availability is not valid: {error}"))?;
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "availability": self.availability,
        })
    }

    /// A definition from JSON: `id` (optional for a new one), `name`, optional `description` and `availability`.
    pub fn from_spec(spec: &Value, existing: Option<&CalendarDef>, next_id: impl FnOnce() -> String) -> Result<Self, String> {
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
        let availability = match spec.get("availability") {
            Some(Value::String(text)) => text.trim().to_string(),
            Some(Value::Null) => String::new(),
            None => existing.map(|old| old.availability.clone()).unwrap_or_default(),
            Some(_) => return Err("availability must be text such as Mo-Fr 08:00-17:00".to_string()),
        };
        let def = CalendarDef { id, name, description, availability };
        def.validate()?;
        Ok(def)
    }
}

/// The model's named calendars as `get_bpmn_calendars` lists them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarsPage {
    pub definitions: Vec<CalendarDef>,
    /// Id of the default calendar used by performers whose calendar setting is blank; None means 24/7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_calendar: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_definitions_validate_and_parse_from_json() {
        let def = CalendarDef::from_spec(&json!({"name": "Day shift", "availability": "Mo-Fr 08:00-17:00"}), None, || "cal_1".into()).unwrap();
        assert_eq!(def.id, "cal_1");
        assert_eq!(def.to_json()["availability"], "Mo-Fr 08:00-17:00");
        assert!(CalendarDef::from_spec(&json!({"name": "Bad", "availability": "Mo 25:00-26:00"}), None, || "cal_2".into()).is_err());
        assert!(CalendarDef::from_spec(&json!({"name": "Empty"}), None, || "cal_2".into()).is_err());
        assert!(CalendarDef { id: "1 bad".into(), ..def.clone() }.validate().is_err());
        assert!(CalendarDef { id: "cal_2".into(), name: "  ".into(), ..def.clone() }.validate().is_err());
        assert!(CalendarDef::from_spec(&json!({"name": "Renamed", "availability": "Daily 09:00-12:00"}), Some(&def), || unreachable!()).unwrap().id == "cal_1");
    }
}
