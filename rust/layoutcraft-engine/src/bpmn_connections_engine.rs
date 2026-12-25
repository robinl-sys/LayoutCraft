//! BPMN connection advice for the drawing (`docs/83-bpmn-connections.md`, BP-78): for a BPMN shape being connected, which
//! shapes on the page may be the other end, what kind of connection each becomes, and in plain words why not. The rules live in
//! `layoutcraft-bpmn/src/connections.rs`; this module only maps drawn shapes and their pool membership onto them. Changes nothing.

use std::collections::HashMap;

use layoutcraft_bpmn::connections::{connection, forced_connection, EndpointKind, FlowKind, PoolRelation};
use layoutcraft_bpmn::notation::Spec;
use serde_json::{json, Map, Value};

use crate::Engine;

fn parse_kind(text: &str) -> Option<FlowKind> {
    match text {
        "sequenceFlow" => Some(FlowKind::Sequence),
        "messageFlow" => Some(FlowKind::Message),
        "association" => Some(FlowKind::Association),
        "dataAssociation" => Some(FlowKind::DataAssociation),
        _ => None,
    }
}

fn relation(from: Option<&str>, to: Option<&str>) -> PoolRelation {
    match (from, to) {
        (Some(from), Some(to)) if from == to => PoolRelation::Same,
        (Some(_), Some(_)) => PoolRelation::Different,
        (None, None) => PoolRelation::Neither,
        _ => PoolRelation::Partial,
    }
}

impl Engine {
    /// The pool (its BPMN id) each BPMN shape belongs to: a pool shape to itself, another shape to the smallest pool shape that
    /// holds its centre, or none. Mirrors how the export assigns elements to pools.
    fn bpmn_pool_membership(&self, page: usize, specs: &HashMap<String, (Spec, String)>) -> Result<HashMap<String, Option<String>>, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let mut pools: Vec<(&str, f64, f64, f64, f64, String)> = Vec::new();
        for (visio, (spec, _)) in specs {
            if !matches!(spec, Spec::Pool { .. }) {
                continue;
            }
            let Some(shape) = page_data.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(visio.as_str())) else { continue };
            let id = shape.data.iter().find(|row| row.name == "BPMN_Id").map(|row| row.value.clone()).filter(|id| !id.is_empty()).unwrap_or_else(|| format!("Shape_{visio}"));
            pools.push((visio.as_str(), shape.x, shape.y, shape.w, shape.h, id));
        }
        let mut out = HashMap::new();
        for (visio, (spec, _)) in specs {
            let pool = if matches!(spec, Spec::Pool { .. }) {
                pools.iter().find(|pool| pool.0 == visio.as_str()).map(|pool| pool.5.clone())
            } else {
                let Some(shape) = page_data.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(visio.as_str())) else { continue };
                let (cx, cy) = (shape.x + shape.w / 2.0, shape.y + shape.h / 2.0);
                pools
                    .iter()
                    .filter(|pool| cx >= pool.1 && cx <= pool.1 + pool.3 && cy >= pool.2 && cy <= pool.2 + pool.4)
                    .min_by(|a, b| (a.3 * a.4).partial_cmp(&(b.3 * b.4)).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|pool| pool.5.clone())
            };
            out.insert(visio.clone(), pool);
        }
        Ok(out)
    }

    /// While a connector is pulled from the BPMN shape `from`, what every other shape on the page may be for its other end:
    /// `{bpmn, from: {shape, kind, pool, existingKind}, targets: {<shape id>: {allowed, kind, reason}}}`. When `existing_connector`
    /// is given and has a BPMN connection kind in its `BPMN_Type` row, the target must be legal for that same kind (moving an end
    /// of an existing message flow cannot turn it into a sequence flow). A shape that is not a BPMN stencil shape returns
    /// `bpmn: false`. Changes nothing.
    pub fn bpmn_connection_guide(&self, page: usize, from: &str, existing_connector: Option<&str>) -> Result<Value, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        if !page_data.shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(from)) {
            return Err(format!("shape {from} not found"));
        }
        let specs = self.bpmn_shape_specs(page)?;
        let Some(from_spec) = specs.get(from).map(|(spec, _)| *spec) else {
            return Ok(json!({"bpmn": false, "from": from, "targets": {}}));
        };
        let from_kind = EndpointKind::from_spec(from_spec);
        let memberships = self.bpmn_pool_membership(page, &specs)?;
        let from_pool = memberships.get(from).and_then(|pool| pool.clone());
        let existing_kind = existing_connector.and_then(|connector| self.shape_data(page, connector).get("BPMN_Type").cloned()).and_then(|kind| parse_kind(&kind));
        let mut targets = Map::new();
        for shape in &page_data.shapes {
            let Some(visio) = shape.visio_id.as_deref() else { continue };
            if visio == from {
                continue;
            }
            let Some(to_spec) = specs.get(visio).map(|(spec, _)| *spec) else {
                targets.insert(
                    visio.to_string(),
                    json!({"allowed": false, "kind": Value::Null, "reason": "Only BPMN shapes can be connected as a BPMN flow."}),
                );
                continue;
            };
            let to_kind = EndpointKind::from_spec(to_spec);
            let to_pool = memberships.get(visio).and_then(|pool| pool.as_deref());
            let pools = relation(from_pool.as_deref(), to_pool);
            let verdict = match existing_kind {
                Some(kind) => forced_connection(from_kind, to_kind, pools, kind),
                None => connection(from_kind, to_kind, pools),
            };
            targets.insert(
                visio.to_string(),
                json!({
                    "allowed": verdict.allowed,
                    "kind": verdict.kind.map(FlowKind::bpmn_type),
                    "reason": verdict.reason,
                }),
            );
        }
        Ok(json!({
            "bpmn": true,
            "from": {
                "shape": from,
                "kind": from_kind.word(),
                "pool": from_pool,
                "existingKind": existing_kind.map(FlowKind::bpmn_type),
            },
            "targets": Value::Object(targets),
        }))
    }
}
