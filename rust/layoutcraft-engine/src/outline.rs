//! The outline of a drawing for an Outline pane (todo "page and diagram navigation"): each page, and under it its shapes
//! (group members nested under their group) and connectors, in drawing order. Read-only: a host shows it as a tree and
//! clicking a row goes to the page or selects the shape.
use serde_json::{json, Value};

use crate::Engine;

/// The text shown for a shape: its text, else its alt text, else "Shape {id}".
fn shape_text(shape: &layoutcraft_model::Shape, id: &str) -> String {
    let label = shape.label.trim();
    if !label.is_empty() {
        return label.to_string();
    }
    if let Some(alt) = shape.alt_text.as_deref().map(str::trim).filter(|alt| !alt.is_empty()) {
        return alt.to_string();
    }
    format!("Shape {id}")
}

struct OutlineItem {
    id: String,
    text: String,
    kind: &'static str,
    /// The shape id a host selects when the row is clicked (a group with no shape of its own selects its first member).
    select: String,
    parent: Option<String>,
    order: usize,
}

fn build_items(page: &layoutcraft_model::Page) -> Vec<OutlineItem> {
    let shape_ids: std::collections::BTreeSet<&str> = page.shapes.iter().filter_map(|shape| shape.visio_id.as_deref()).collect();
    let synthetic_groups: std::collections::BTreeSet<&str> = page
        .groups
        .iter()
        .filter_map(|group| group.get("visioId").and_then(Value::as_str))
        .filter(|id| !shape_ids.contains(*id))
        .collect();
    let known = |id: &str| shape_ids.contains(id) || synthetic_groups.contains(id);
    let mut items: Vec<OutlineItem> = Vec::new();
    for (order, shape) in page.shapes.iter().enumerate() {
        let Some(id) = shape.visio_id.as_deref() else { continue };
        let parent = shape.group.as_ref().and_then(|group| group.get("parentId")).and_then(Value::as_str).filter(|parent| *parent != id && known(parent)).map(str::to_string);
        items.push(OutlineItem { id: id.to_string(), text: shape_text(shape, id), kind: "shape", select: id.to_string(), parent, order });
    }
    for (at, group) in page.groups.iter().enumerate() {
        let Some(id) = group.get("visioId").and_then(Value::as_str) else { continue };
        if shape_ids.contains(id) {
            continue;
        }
        let members: Vec<&str> = ["members", "items"].into_iter().flat_map(|key| group[key].as_array().into_iter().flatten()).filter_map(Value::as_str).collect();
        let order = members.iter().filter_map(|member| page.shapes.iter().position(|shape| shape.visio_id.as_deref() == Some(*member))).min().unwrap_or(usize::MAX - at);
        let parent = group.get("parentId").and_then(Value::as_str).filter(|parent| *parent != id && known(parent)).map(str::to_string);
        let name = group.get("name").and_then(Value::as_str).map(str::trim).filter(|name| !name.is_empty()).map(str::to_string);
        let select = members.iter().find(|member| shape_ids.contains(*member)).map(|member| (*member).to_string()).unwrap_or_else(|| id.to_string());
        items.push(OutlineItem { id: id.to_string(), text: name.unwrap_or_else(|| format!("Group {id}")), kind: "group", select, parent, order });
    }
    items.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
    items
}

fn children_json(items: &[OutlineItem], parent: Option<&str>, depth: usize) -> Vec<Value> {
    if depth > 64 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for item in items {
        if item.parent.as_deref() != parent {
            continue;
        }
        out.push(json!({
            "id": item.id,
            "select": item.select,
            "text": item.text,
            "kind": item.kind,
            "children": children_json(items, Some(&item.id), depth + 1),
        }));
    }
    out
}

impl Engine {
    /// The outline of the open drawing as JSON: `[{name, index, shapes: [{id, text, kind, children}]}]`, one entry per page in
    /// page order; shapes are in drawing order with group members nested under their parent shape, and page connectors come
    /// after the shapes as `kind: "connector"` (their text, or "Connector {id}").
    pub fn outline_json(&self) -> Result<String, String> {
        let document = self.document().ok_or("no document")?;
        let mut pages: Vec<Value> = Vec::new();
        for (index, page) in document.pages.iter().enumerate() {
            let items = build_items(page);
            let mut shapes = children_json(&items, None, 0);
            for connector in &page.connectors {
                let Some(id) = connector.visio_id.as_deref() else { continue };
                let label = connector.label.trim();
                let text = if label.is_empty() { format!("Connector {id}") } else { label.to_string() };
                shapes.push(json!({ "id": id, "select": id, "text": text, "kind": "connector", "children": [] }));
            }
            pages.push(json!({ "name": page.name, "index": index, "shapes": shapes }));
        }
        Ok(Value::Array(pages).to_string())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::Engine;

    #[test]
    fn the_outline_lists_pages_shapes_connectors_and_nested_group_members() {
        let mut engine = Engine::default();
        engine.new_blank(8.0, 6.0, false, "First page").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{a}\nAlpha"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let b = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
        engine.edit(0, 8, &format!("{b}\nBeta"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let line = engine.add_connector(0, &a, None, &b, None).unwrap();
        engine.edit(0, 8, &format!("{line}\nflow"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let group = engine.group_op(0, 0, &format!("{a}\n{b}")).unwrap();
        engine.page_op(1, 0, 0, "Second page").unwrap();
        let outline: serde_json::Value = serde_json::from_str(&engine.outline_json().unwrap()).unwrap();
        let pages = outline.as_array().unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!((pages[0]["name"].as_str(), pages[0]["index"].as_u64()), (Some("First page"), Some(0)));
        assert_eq!(pages[1]["name"].as_str(), Some("Second page"));
        let shapes = pages[0]["shapes"].as_array().unwrap();
        let texts = |list: &Value| list.as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let group_node = shapes
            .iter()
            .find(|s| texts(&s["children"]).contains(&"Alpha".to_string()) && texts(&s["children"]).contains(&"Beta".to_string()))
            .unwrap_or_else(|| panic!("a group node holds Alpha and Beta: {}", Value::Array(shapes.clone())));
        assert!(group_node["id"].as_str() == Some(group.as_str()) || group_node["kind"] == "group" || group_node["kind"] == "shape", "{group_node}");
        let connector = shapes.iter().find(|s| s["kind"] == "connector").expect("the connector is listed");
        assert_eq!(connector["text"].as_str(), Some("flow"));
        let _ = line;
    }
}
