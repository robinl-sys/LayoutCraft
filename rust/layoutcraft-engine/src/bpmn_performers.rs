//! BPMN performers and resources (BP-79, docs/84-bpmn-performers.md): the pure definitions, validation and snapshot types.
//!
//! A performer is a business Role or Entity with a name and a description. Definitions are model-wide (the document metadata part);
//! process performers are stored there by process id and activity performers in the `BPMN_Performers` Shape Data row of the activity.
//! The definitions are also the default resources a later simulation Level 3 can use.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const PERFORMERS_ROW: &str = "BPMN_Performers";
pub const MAX_PERFORMER_NAME: usize = 120;
pub const MAX_PERFORMER_DESCRIPTION: usize = 2000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PerformerKind {
    #[default]
    Role,
    Entity,
}

impl PerformerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PerformerKind::Role => "role",
            PerformerKind::Entity => "entity",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "role" => Some(PerformerKind::Role),
            "entity" => Some(PerformerKind::Entity),
            _ => None,
        }
    }
}

/// One performer/resource definition: a Role or an Entity with a name and a description.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerformerDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: PerformerKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl PerformerDef {
    pub fn validate(&self) -> Result<(), String> {
        let mut chars = self.id.chars();
        let valid_id = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) && self.id.len() <= 128;
        if !valid_id {
            return Err("the performer id must start with a letter or underscore and use letters, digits, underscore, hyphen or dot, at most 128 characters".to_string());
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_PERFORMER_NAME {
            return Err(format!("the performer name must be 1 to {MAX_PERFORMER_NAME} characters"));
        }
        if name.chars().any(char::is_control) {
            return Err("the performer name has a control character".to_string());
        }
        if self.description.chars().count() > MAX_PERFORMER_DESCRIPTION || self.description.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
            return Err(format!("the performer description may have at most {MAX_PERFORMER_DESCRIPTION} characters and no control characters"));
        }
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "kind": self.kind.as_str(), "description": self.description})
    }

    /// A definition from JSON (`id` optional for a new one; `name`, `kind` role or entity, optional `description`).
    pub fn from_spec(spec: &Value, existing: Option<&PerformerDef>, next_id: impl FnOnce() -> String) -> Result<Self, String> {
        let text = |key: &str| spec.get(key).and_then(Value::as_str);
        let id = match existing {
            Some(old) => old.id.clone(),
            None => text("id").map(str::trim).filter(|id| !id.is_empty()).map(str::to_string).unwrap_or_else(next_id),
        };
        let name = match text("name") {
            Some(name) => name.trim().to_string(),
            None => existing.map(|old| old.name.clone()).unwrap_or_default(),
        };
        let kind = match text("kind") {
            Some(kind) => PerformerKind::parse(kind).ok_or_else(|| format!("\"{kind}\" is not a performer kind (role or entity)."))?,
            None => existing.map(|old| old.kind).unwrap_or_default(),
        };
        let description = match text("description") {
            Some(description) => description.trim().to_string(),
            None => existing.map(|old| old.description.clone()).unwrap_or_default(),
        };
        let def = PerformerDef { id, name, kind, description };
        def.validate()?;
        Ok(def)
    }
}

/// The performer ids stored in a `BPMN_Performers` row (`;` separated, empty for none).
pub fn parse_ids(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split(';').map(str::trim).filter(|part| !part.is_empty()) {
        if !out.iter().any(|known| known == part) {
            out.push(part.to_string());
        }
    }
    out
}

pub fn row_text(ids: &[String]) -> String {
    ids.join(";")
}

/// Validate an assignment list: every id names a definition, no duplicates, order kept.
pub fn validate_ids(ids: &[String], definitions: &[PerformerDef]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if definitions.iter().all(|def| def.id != id) {
            return Err(format!("the performer \"{id}\" is not defined"));
        }
        if !out.iter().any(|known| known == id) {
            out.push(id.to_string());
        }
    }
    Ok(out)
}

/// One process with its assigned performer ids, as the Performers window and MCP list it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformerProcess {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    pub performers: Vec<String>,
}

/// One BPMN element of the page; `activity` tells whether performers can be assigned to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformerElement {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub activity: bool,
    pub performers: Vec<String>,
}

/// The page's performers picture, for the Performers window and MCP `get_bpmn_performers`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformersPage {
    pub page: usize,
    pub page_name: String,
    pub definitions: Vec<PerformerDef>,
    /// The definitions as the default resources of a later simulation Level 3 (same order as `definitions`).
    pub default_resources: Vec<PerformerDef>,
    pub processes: Vec<PerformerProcess>,
    pub elements: Vec<PerformerElement>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_validate_and_assignments_keep_known_unique_ids_in_order() {
        let role = PerformerDef { id: "perf_1".into(), name: "Buyer".into(), kind: PerformerKind::Role, description: "Places orders".into() };
        let entity = PerformerDef::from_spec(&json!({"name":"Warehouse","kind":"entity"}), None, || "perf_2".into()).unwrap();
        assert_eq!(entity.kind, PerformerKind::Entity);
        assert!(entity.validate().is_ok());
        assert!(PerformerDef::from_spec(&json!({"name":"X","kind":"team"}), None, || "perf_3".into()).is_err());
        assert!(PerformerDef { id: "1 bad".into(), ..role.clone() }.validate().is_err());
        assert!(PerformerDef { id: "Res-1".into(), ..role.clone() }.validate().is_ok(), "BPMN resource ids may carry hyphens");
        assert!(PerformerDef { id: "a;b".into(), ..role.clone() }.validate().is_err(), "an id cannot break the row separator");
        assert!(PerformerDef { id: "perf_9".into(), name: "  ".into(), kind: PerformerKind::Role, description: String::new() }.validate().is_err());
        let defs = vec![role.clone(), entity.clone()];
        assert_eq!(parse_ids("perf_1; perf_2;perf_1;"), vec!["perf_1", "perf_2"]);
        assert_eq!(row_text(&parse_ids("perf_1;perf_2")), "perf_1;perf_2");
        assert_eq!(validate_ids(&["perf_2".into(), "perf_1".into(), "perf_2".into()], &defs).unwrap(), vec!["perf_2", "perf_1"]);
        assert!(validate_ids(&["perf_9".into()], &defs).is_err());
        assert_eq!(PerformerDef::from_spec(&json!({"name":"Renamed"}), Some(&role), || unreachable!()).unwrap().id, "perf_1");
    }
}
