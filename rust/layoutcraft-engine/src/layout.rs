//! Automatic layout (todo T3-02): put the shapes of a page (or of a selection) in layers along their connectors, top to bottom or left to right.
//! A layered layout in four steps, all deterministic (ties are broken by the shapes' present places and then by their ids, so the same drawing
//! gives the same layout every time):
//!
//! 1. an arrow that closes a loop is set aside (a depth first walk from the shapes nothing points to, in place order),
//! 2. each shape goes into the layer after the last shape that points to it (the longest path),
//! 3. inside a layer the shapes are ordered by the average place of the shapes they are connected to (two sweeps), which keeps crossings few,
//! 4. the layers are laid out one after the other with a gap, and inside its layer each shape moves as near the shapes it is connected to
//!    as the order and the gap allow (so connectors run straight where they can); the whole is centred on the middle of the shapes' old box.
//!
//! Locked shapes (position locked) and shapes inside a group stay where they are and are left out of the layers. `layout_plan` only computes the
//! moves (the preview); `layout_apply` makes them, ONE undo step. Inches, y up.
use crate::Engine;
use std::collections::{BTreeMap, BTreeSet};

/// How far apart the shapes are put: the gap between neighbours in a layer, in inches; the gap between layers is one and a half times it.
pub const SPACING_PRESETS: [(&str, f64); 3] = [("Tight", 0.3), ("Normal", 0.5), ("Loose", 0.9)];

/// One shape to move by (`dx`, `dy`) inches (y up).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutMove {
    pub id: String,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone)]
struct Node {
    id: String,
    /// Centre and size in inches, y up.
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
}

fn uf_find(parent: &mut BTreeMap<String, String>, id: &str) -> String {
    let current = parent.get(id).cloned().unwrap_or_else(|| id.to_string());
    if current == id {
        return current;
    }
    let root = uf_find(parent, &current);
    parent.insert(id.to_string(), root.clone());
    root
}

fn uf_union(parent: &mut BTreeMap<String, String>, a: &str, b: &str) {
    let (ra, rb) = (uf_find(parent, a), uf_find(parent, b));
    if ra != rb {
        parent.insert(ra, rb);
    }
}

/// The places closest (least squares) to `wanted` that keep the given order, neighbours `apart[k]` or more from centre to
/// centre: neighbours that would come closer are moved as one block (pool adjacent violators).
fn spread(wanted: &[f64], apart: &[f64]) -> Vec<f64> {
    let mut offset = 0.0;
    // blocks of (sum, count) of the wanted places less the room taken before each shape; their means must not decrease
    let mut blocks: Vec<(f64, usize)> = Vec::new();
    let mut offsets = Vec::with_capacity(wanted.len());
    for (k, &place) in wanted.iter().enumerate() {
        if k > 0 {
            offset += apart[k - 1];
        }
        offsets.push(offset);
        let mut block = (place - offset, 1);
        while let Some(&(sum, count)) = blocks.last() {
            if sum / (count as f64) < block.0 / (block.1 as f64) {
                break;
            }
            blocks.pop();
            block = (block.0 + sum, block.1 + count);
        }
        blocks.push(block);
    }
    let means = blocks.iter().flat_map(|&(sum, count)| std::iter::repeat_n(sum / count as f64, count));
    means.zip(offsets).map(|(mean, offset)| mean + offset).collect()
}

/// The moves that lay `nodes` out along `edges` (indices into `nodes`), `down` for layers from top to bottom, else from left to right.
fn plan(nodes: &[Node], edges: &[(usize, usize)], down: bool, gap: f64) -> Vec<LayoutMove> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    // the position along the layer axis (x for down, y reversed for right) and along the layers (y reversed for down, x for right), the "before" order
    let along = |i: usize| if down { -nodes[i].cy } else { nodes[i].cx };
    let across = |i: usize| if down { nodes[i].cx } else { -nodes[i].cy };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| (along(*a), across(*a), &nodes[*a].id).partial_cmp(&(along(*b), across(*b), &nodes[*b].id)).unwrap_or(std::cmp::Ordering::Equal));
    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut has_in = vec![false; n];
    for &(a, b) in edges {
        if a != b && !outs[a].contains(&b) {
            outs[a].push(b);
            has_in[b] = true;
        }
    }
    for list in &mut outs {
        list.sort_by_key(|i| order.iter().position(|o| o == i));
    }
    // 1. depth first: the arrows to a shape on the walk's stack close a loop and are dropped
    let mut kept: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut state = vec![0u8; n]; // 0 new, 1 on the stack, 2 done
    let roots: Vec<usize> = order.iter().copied().filter(|i| !has_in[*i]).chain(order.iter().copied()).collect();
    for root in roots {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0usize)];
        state[root] = 1;
        while let Some(&(node, next)) = stack.last() {
            if next < outs[node].len() {
                stack.last_mut().map(|top| top.1 += 1);
                let target = outs[node][next];
                match state[target] {
                    1 => {} // a back arrow: dropped
                    s => {
                        kept[node].push(target);
                        if s == 0 {
                            state[target] = 1;
                            stack.push((target, 0));
                        }
                    }
                }
            } else {
                state[node] = 2;
                stack.pop();
            }
        }
    }
    // 2. layers by the longest path (the kept arrows have no loop)
    let mut layer = vec![0usize; n];
    let mut indegree = vec![0usize; n];
    for list in &kept {
        for &t in list {
            indegree[t] += 1;
        }
    }
    let mut ready: Vec<usize> = order.iter().copied().filter(|i| indegree[*i] == 0).collect();
    while let Some(node) = ready.first().copied() {
        ready.remove(0);
        for &t in &kept[node] {
            layer[t] = layer[t].max(layer[node] + 1);
            indegree[t] -= 1;
            if indegree[t] == 0 {
                ready.push(t);
            }
        }
    }
    let depth = layer.iter().copied().max().unwrap_or(0) + 1;
    // 3. ordering with few crossings: two sweeps of the average place of the neighbours in the layer before (down) and after
    // (up). A connector that spans more than one layer gets a zero-size dummy in every layer it crosses, so it takes its place
    // in the ordering (and a gap in the placement) and is not left out of the crossing reduction.
    let mut aug: Vec<Node> = nodes.to_vec();
    let mut aug_layer: Vec<usize> = layer.clone();
    let mut steps: Vec<(usize, usize)> = Vec::new();
    for (a, list) in kept.iter().enumerate() {
        for &b in list {
            let (la, lb) = (layer[a], layer[b]);
            if lb <= la {
                continue;
            }
            let mut previous = a;
            for step in (la + 1)..lb {
                let dummy = aug.len();
                let t = (step - la) as f64 / (lb - la) as f64;
                let (cx, cy) = (nodes[a].cx + (nodes[b].cx - nodes[a].cx) * t, nodes[a].cy + (nodes[b].cy - nodes[a].cy) * t);
                aug.push(Node { id: format!("\u{0}{dummy}"), cx, cy, w: 0.0, h: 0.0 });
                aug_layer.push(step);
                steps.push((previous, dummy));
                previous = dummy;
            }
            steps.push((previous, b));
        }
    }
    let total_nodes = aug.len();
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for i in 0..total_nodes {
        rows[aug_layer[i]].push(i);
    }
    for row in &mut rows {
        row.sort_by(|a, b| {
            let across = |i: usize| if down { aug[i].cx } else { -aug[i].cy };
            (across(*a), &aug[*a].id).partial_cmp(&(across(*b), &aug[*b].id)).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    let mut place = vec![0.0f64; total_nodes];
    for row in &rows {
        for (k, &i) in row.iter().enumerate() {
            place[i] = k as f64;
        }
    }
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); total_nodes];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); total_nodes];
    for &(a, b) in &steps {
        preds[b].push(a);
        succs[a].push(b);
    }
    for sweep in 0..2 {
        let layers: Vec<usize> = if sweep == 0 { (1..depth).collect() } else { (0..depth.saturating_sub(1)).rev().collect() };
        for l in layers {
            let mut keyed: Vec<(f64, f64, String, usize)> = rows[l]
                .iter()
                .map(|&i| {
                    let list = if sweep == 0 { &preds[i] } else { &succs[i] };
                    let average = if list.is_empty() { place[i] } else { list.iter().map(|&j| place[j]).sum::<f64>() / list.len() as f64 };
                    let across = if down { aug[i].cx } else { -aug[i].cy };
                    (average, across, aug[i].id.clone(), i)
                })
                .collect();
            keyed.sort_by(|a, b| (a.0, a.1, &a.2).partial_cmp(&(b.0, b.1, &b.2)).unwrap_or(std::cmp::Ordering::Equal));
            rows[l] = keyed.iter().map(|k| k.3).collect();
            for (k, &i) in rows[l].iter().enumerate() {
                place[i] = k as f64;
            }
        }
    }
    // 4. coordinates: layers one after the other from the old box's start, each layer centred on the old box's middle across;
    // a dummy takes no width but keeps its gap, leaving room for the connector that crosses the layer.
    let aug_along = |i: usize| if down { -aug[i].cy } else { aug[i].cx };
    let aug_across = |i: usize| if down { aug[i].cx } else { -aug[i].cy };
    let extent_along = |i: usize| if down { aug[i].h } else { aug[i].w };
    let extent_across = |i: usize| if down { aug[i].w } else { aug[i].h };
    let start = (0..n).map(|i| aug_along(i) - extent_along(i) / 2.0).fold(f64::MAX, f64::min);
    let (lo, hi) = (
        (0..n).map(|i| aug_across(i) - extent_across(i) / 2.0).fold(f64::MAX, f64::min),
        (0..n).map(|i| aug_across(i) + extent_across(i) / 2.0).fold(f64::MIN, f64::max),
    );
    let middle = (lo + hi) / 2.0;
    let mut new_along = vec![0.0; total_nodes];
    let mut new_across = vec![0.0; total_nodes];
    let mut cursor = start;
    for row in &rows {
        if row.is_empty() {
            continue;
        }
        let thick = row.iter().map(|&i| extent_along(i)).fold(0.0, f64::max);
        let total: f64 = row.iter().map(|&i| extent_across(i)).sum::<f64>() + gap * (row.len() - 1) as f64;
        let mut at = middle - total / 2.0;
        for &i in row {
            new_along[i] = cursor + thick / 2.0;
            new_across[i] = at + extent_across(i) / 2.0;
            at += extent_across(i) + gap;
        }
        cursor += thick + gap * 1.5;
    }
    // line the layers up on the connectors: down, up and down again, each shape goes as near the middle of the shapes it is
    // connected to in the layer before (or after) as the order and the gap in its own layer allow
    for sweep in 0..3 {
        let layers: Vec<usize> = if sweep == 1 { (0..depth.saturating_sub(1)).rev().collect() } else { (1..depth).collect() };
        for l in layers {
            let row = &rows[l];
            let wanted: Vec<f64> = row
                .iter()
                .map(|&i| {
                    let list = if sweep == 1 { &succs[i] } else { &preds[i] };
                    if list.is_empty() { new_across[i] } else { list.iter().map(|&j| new_across[j]).sum::<f64>() / list.len() as f64 }
                })
                .collect();
            let apart: Vec<f64> = row.windows(2).map(|pair| (extent_across(pair[0]) + extent_across(pair[1])) / 2.0 + gap).collect();
            for (&i, at) in row.iter().zip(spread(&wanted, &apart)) {
                new_across[i] = at;
            }
        }
    }
    // the shapes stay centred on the old box's middle
    let (left, right) = (
        (0..n).map(|i| new_across[i] - extent_across(i) / 2.0).fold(f64::MAX, f64::min),
        (0..n).map(|i| new_across[i] + extent_across(i) / 2.0).fold(f64::MIN, f64::max),
    );
    let shift = middle - (left + right) / 2.0;
    for at in &mut new_across {
        *at += shift;
    }
    let mut moves = Vec::new();
    for i in 0..n {
        // back to page inches, y up
        let (nx, ny) = if down { (new_across[i], -new_along[i]) } else { (new_along[i], -new_across[i]) };
        let (dx, dy) = (nx - nodes[i].cx, ny - nodes[i].cy);
        if dx.abs() > 1e-6 || dy.abs() > 1e-6 {
            moves.push(LayoutMove { id: nodes[i].id.clone(), dx, dy });
        }
    }
    moves
}

/// Where one tree node is put: leaves side by side along the across axis, each parent centred over its children's places.
fn place_tree_node(node: usize, level: usize, children: &[Vec<usize>], nodes: &[Node], down: bool, gap: f64, depth: &mut [usize], across: &mut [f64], cursor: &mut f64) {
    depth[node] = level;
    let size_across = |i: usize| if down { nodes[i].w } else { nodes[i].h };
    if children[node].is_empty() {
        across[node] = *cursor + size_across(node) / 2.0;
        *cursor += size_across(node) + gap;
    } else {
        for &child in &children[node] {
            place_tree_node(child, level + 1, children, nodes, down, gap, depth, across, cursor);
        }
        let total: f64 = children[node].iter().map(|child| across[*child]).sum();
        across[node] = total / children[node].len() as f64;
    }
}

/// The moves a tree (org-chart) layout makes: parent above children (or left of them), each parent centred over its children,
/// leaves side by side; a node has one parent (the first connector into it), a loop edge is dropped, and `root` makes that node
/// the root (edges into it are dropped).
fn plan_tree(nodes: &[Node], edges: &[(usize, usize)], down: bool, gap: f64, root: Option<usize>, chosen_parents: &[(usize, usize)]) -> Vec<LayoutMove> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let along = |i: usize| if down { -nodes[i].cy } else { nodes[i].cx };
    let across = |i: usize| if down { nodes[i].cx } else { -nodes[i].cy };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| (along(*a), across(*a), &nodes[*a].id).partial_cmp(&(along(*b), across(*b), &nodes[*b].id)).unwrap_or(std::cmp::Ordering::Equal));
    let mut parent: Vec<Option<usize>> = vec![None; n];
    if let Some(chosen) = root {
        // a chosen root turns the tree: walk the connectors in both directions out from it (breadth first, in place order)
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &(a, b) in edges {
            if a != b {
                adjacency[a].push(b);
                adjacency[b].push(a);
            }
        }
        for list in &mut adjacency {
            list.sort_by_key(|i| order.iter().position(|o| o == i));
            list.dedup();
        }
        let mut seen = vec![false; n];
        seen[chosen] = true;
        let mut queue = std::collections::VecDeque::from([chosen]);
        while let Some(node) = queue.pop_front() {
            for &next in &adjacency[node] {
                if !seen[next] {
                    seen[next] = true;
                    parent[next] = Some(node);
                    queue.push_back(next);
                }
            }
        }
    }
    // chosen parents go first, so that the connectors below cannot take those shapes (the caller has checked them)
    for &(child, chosen) in chosen_parents {
        parent[child] = Some(chosen);
    }
    for &(a, b) in edges {
        if a == b || Some(b) == root || parent[b].is_some() {
            continue;
        }
        // adding a -> b closes a loop when a is already a descendant of b
        let mut cursor = Some(a);
        let mut loop_edge = false;
        while let Some(shape) = cursor {
            if shape == b {
                loop_edge = true;
                break;
            }
            cursor = parent[shape];
        }
        if !loop_edge {
            parent[b] = Some(a);
        }
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for index in 0..n {
        if let Some(p) = parent[index] {
            children[p].push(index);
        }
    }
    for list in &mut children {
        list.sort_by_key(|i| order.iter().position(|o| o == i));
    }
    let mut roots: Vec<usize> = Vec::new();
    if let Some(r) = root {
        roots.push(r);
    }
    for &i in &order {
        if parent[i].is_none() && Some(i) != root {
            roots.push(i);
        }
    }
    let size_along = |i: usize| if down { nodes[i].h } else { nodes[i].w };
    let size_across = |i: usize| if down { nodes[i].w } else { nodes[i].h };
    let mut depth = vec![0usize; n];
    let mut new_across = vec![0.0f64; n];
    let start_across = (0..n).map(|i| across(i) - size_across(i) / 2.0).fold(f64::MAX, f64::min);
    let mut cursor_across = start_across;
    for root_node in roots {
        place_tree_node(root_node, 0, &children, nodes, down, gap, &mut depth, &mut new_across, &mut cursor_across);
    }
    let levels = depth.iter().copied().max().unwrap_or(0) + 1;
    let mut thick = vec![0.0f64; levels];
    for i in 0..n {
        thick[depth[i]] = thick[depth[i]].max(size_along(i));
    }
    let start = order.iter().map(|&i| along(i) - size_along(i) / 2.0).fold(f64::MAX, f64::min);
    let mut new_along = vec![0.0f64; n];
    let mut cursor = start;
    for level in 0..levels {
        cursor += thick[level] / 2.0;
        for i in 0..n {
            if depth[i] == level {
                new_along[i] = cursor;
            }
        }
        cursor += thick[level] / 2.0 + gap * 1.5;
    }
    let mut moves = Vec::new();
    for i in 0..n {
        let (nx, ny) = if down { (new_across[i], -new_along[i]) } else { (new_along[i], -new_across[i]) };
        let (dx, dy) = (nx - nodes[i].cx, ny - nodes[i].cy);
        if dx.abs() > 1e-6 || dy.abs() > 1e-6 {
            moves.push(LayoutMove { id: nodes[i].id.clone(), dx, dy });
        }
    }
    moves
}

impl Engine {
    /// The moves an automatic layout of `page` would make (the preview; nothing changes). `ids` are the shapes to lay out (none: every page-level
    /// shape that is not a connector); `down` lays the layers out from top to bottom, else from left to right; `spacing` is 0 Tight, 1 Normal or
    /// 2 Loose (`SPACING_PRESETS`). Locked shapes and shapes in groups are not moved. Connectors follow their shapes when the moves are made.
    pub fn layout_plan(&self, page: usize, ids: &[String], down: bool, spacing: usize) -> Result<Vec<LayoutMove>, String> {
        let gap = SPACING_PRESETS.get(spacing).ok_or("spacing is 0 (tight), 1 (normal) or 2 (loose)")?.1;
        let (nodes, edges) = self.layout_graph(page, ids)?;
        Ok(plan(&nodes, &edges, down, gap))
    }

    /// The shapes and parent-to-child connectors a layout works on: page-level shapes in `ids` (all when empty), not locked,
    /// not inside a group and not lines; connector edges between two of them by shape id.
    fn layout_graph(&self, page: usize, ids: &[String]) -> Result<(Vec<Node>, Vec<(usize, usize)>), String> {
        let document = self.document.as_ref().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or_else(|| format!("no page {page}"))?;
        let package = self.package.as_ref().ok_or("no document")?;
        let height = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.height.unwrap_or(11.0);
        let info: serde_json::Value = serde_json::from_str(&self.group_info_json(page)?).map_err(|e| e.to_string())?;
        let locked: Vec<String> = info.as_array().map_or_else(Vec::new, |list| list.iter().filter(|s| s["locked"] == true || s["editable"] == false).filter_map(|s| s["id"].as_str().map(str::to_string)).collect());
        // the page-level shapes a layout may move, with their boxes in inches (y up): centre x, y and width, height
        let all_shape_ids: Vec<String> = page_data.shapes.iter().filter_map(|shape| shape.visio_id.clone()).collect();
        let mut boxes: BTreeMap<String, (f64, f64, f64, f64)> = BTreeMap::new();
        let mut page_order: Vec<String> = Vec::new();
        for shape in &page_data.shapes {
            let Some(id) = shape.visio_id.as_deref() else { continue };
            if shape.group.is_some() || locked.iter().any(|l| l == id) || (!ids.is_empty() && !ids.iter().any(|wanted| wanted == id)) {
                continue;
            }
            if matches!(shape.shape_type.as_str(), "line") {
                continue;
            }
            boxes.insert(id.to_string(), ((shape.x + shape.w / 2.0) / 96.0, height - (shape.y + shape.h / 2.0) / 96.0, shape.w / 96.0, shape.h / 96.0));
            page_order.push(id.to_string());
        }
        // containers and lists move as one unit with what they hold; a unit with a shape that cannot move (locked, in a group,
        // not in the selection) is left out, so no shape is moved alone out of its container or list
        let mut parent: BTreeMap<String, String> = page_order.iter().map(|id| (id.clone(), id.clone())).collect();
        let mut blocked: BTreeSet<String> = Default::default();
        let mut held_by: BTreeMap<String, String> = Default::default();
        for record in &page_data.containers {
            let Some(root) = record["visioId"].as_str() else { continue };
            let mut held: Vec<String> = Vec::new();
            for key in ["members", "items"] {
                for id in record[key].as_array().into_iter().flatten().filter_map(|value| value.as_str()) {
                    if all_shape_ids.iter().any(|shape| shape == id) && !held.iter().any(|seen| seen == id) {
                        held.push(id.to_string());
                    }
                }
            }
            if held.is_empty() {
                continue;
            }
            let root_movable = boxes.contains_key(root);
            let all_held_movable = held.iter().all(|id| boxes.contains_key(id));
            if root_movable && all_held_movable {
                for id in &held {
                    uf_union(&mut parent, root, id);
                    held_by.entry(id.clone()).or_insert_with(|| root.to_string());
                }
            } else {
                let movable: Vec<String> = held.iter().filter(|id| boxes.contains_key(*id)).cloned().collect();
                if root_movable {
                    blocked.insert(root.to_string());
                    for id in &movable {
                        uf_union(&mut parent, root, id);
                    }
                }
                for id in movable {
                    blocked.insert(id);
                }
            }
        }
        let mut components: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut component_order: Vec<String> = Vec::new();
        for id in &page_order {
            let root = uf_find(&mut parent, id);
            if !components.contains_key(&root) {
                component_order.push(root.clone());
                components.insert(root.clone(), Vec::new());
            }
            components.get_mut(&root).map(|members| members.push(id.clone()));
        }
        let mut nodes: Vec<Node> = Vec::new();
        let mut shape_to_node: BTreeMap<String, usize> = BTreeMap::new();
        for root in component_order {
            let Some(members) = components.remove(&root) else { continue };
            if members.iter().any(|id| blocked.contains(id)) || blocked.contains(&root) {
                continue;
            }
            // the unit is named by its top-most container or list (a unit inside another has no place of its own), else by its first shape
            let record_roots: Vec<&str> = page_data
                .containers
                .iter()
                .filter_map(|record| record["visioId"].as_str())
                .filter(|root| members.iter().any(|id| id == root))
                .collect();
            let representative = record_roots
                .iter()
                .find(|root| !held_by.contains_key(**root))
                .or_else(|| record_roots.first())
                .map(|root| (*root).to_string())
                .unwrap_or_else(|| members[0].clone());
            let (mut left, mut right, mut bottom, mut top) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for id in &members {
                if let Some(&(cx, cy, w, h)) = boxes.get(id) {
                    left = left.min(cx - w / 2.0);
                    right = right.max(cx + w / 2.0);
                    bottom = bottom.min(cy - h / 2.0);
                    top = top.max(cy + h / 2.0);
                }
            }
            let slot = nodes.len();
            nodes.push(Node { id: representative, cx: (left + right) / 2.0, cy: (bottom + top) / 2.0, w: right - left, h: top - bottom });
            for id in members {
                shape_to_node.insert(id, slot);
            }
        }
        let mut edges = Vec::new();
        for connector in &page_data.connectors {
            let sheet = |id: &Option<String>| id.as_deref().map(|id| id.strip_prefix("shape:visio:").unwrap_or(id).to_string());
            let (from, to) = (
                sheet(&connector.from.shape_id).and_then(|id| shape_to_node.get(&id).copied()),
                sheet(&connector.to.shape_id).and_then(|id| shape_to_node.get(&id).copied()),
            );
            if let (Some(a), Some(b)) = (from, to) {
                if a != b {
                    edges.push((a, b));
                }
            }
        }
        Ok((nodes, edges))
    }

    /// The moves a tree (org-chart) layout of `page` would make: each parent above its children (or to their left, with `down`
    /// false), a parent centred over its children, children side by side, one parent per shape (the first connector into it; a
    /// connector that closes a loop is dropped). `root` makes that shape the root and turns the tree: the shapes connected to it
    /// are walked from it in both directions (breadth first, in present place order) so every connected shape hangs from it; a
    /// shape not connected to the root becomes another tree from the shapes nothing points to. `ids`, `spacing`, locked shapes
    /// and shapes in groups are as in `layout_plan`.
    pub fn layout_tree_plan(&self, page: usize, ids: &[String], down: bool, spacing: usize, root: Option<&str>) -> Result<Vec<LayoutMove>, String> {
        self.layout_tree_plan_with(page, ids, down, spacing, root, &[])
    }

    /// The shapes of a tree layout that have connectors from more than one shape, each with those shapes: the places where
    /// `layout_tree_plan_with` can be told which one is the parent.
    pub fn layout_tree_choices(&self, page: usize, ids: &[String]) -> Result<Vec<(String, Vec<String>)>, String> {
        let (nodes, edges) = self.layout_graph(page, ids)?;
        let mut from: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); nodes.len()];
        for &(a, b) in &edges {
            if a != b {
                from[b].insert(a);
            }
        }
        Ok(from.iter().enumerate().filter(|(_, list)| list.len() > 1).map(|(child, list)| (nodes[child].id.clone(), list.iter().map(|&p| nodes[p].id.clone()).collect())).collect())
    }

    /// `layout_tree_plan` with the parent chosen for some shapes: each pair is (shape, parent), and a connector must run from the
    /// parent to the shape. Not together with `root`, which decides every parent itself.
    pub fn layout_tree_plan_with(&self, page: usize, ids: &[String], down: bool, spacing: usize, root: Option<&str>, parents: &[(String, String)]) -> Result<Vec<LayoutMove>, String> {
        let gap = SPACING_PRESETS.get(spacing).ok_or("spacing is 0 (tight), 1 (normal) or 2 (loose)")?.1;
        let (nodes, edges) = self.layout_graph(page, ids)?;
        if root.is_some() && !parents.is_empty() {
            return Err("chosen parents cannot be used with a chosen root".to_string());
        }
        let index = |id: &str| nodes.iter().position(|node| node.id == id).ok_or_else(|| format!("shape {id} is not one of the shapes to lay out"));
        let mut chosen: BTreeMap<usize, usize> = BTreeMap::new();
        for (child, parent) in parents {
            let (c, p) = (index(child)?, index(parent)?);
            if c == p || !edges.contains(&(p, c)) {
                return Err(format!("no connector runs from shape {parent} to shape {child}"));
            }
            chosen.insert(c, p);
        }
        for &start in chosen.keys() {
            let mut cursor = chosen.get(&start);
            for _ in 0..chosen.len() {
                if cursor == Some(&start) {
                    return Err("the chosen parents make a loop".to_string());
                }
                cursor = cursor.and_then(|at| chosen.get(at));
            }
        }
        let chosen: Vec<(usize, usize)> = chosen.into_iter().collect();
        let root_index = match root {
            None => None,
            Some(id) => Some(nodes.iter().position(|node| node.id == id).ok_or_else(|| format!("shape {id} is not one of the shapes to lay out (locked shapes and shapes in groups are not laid out)"))?),
        };
        Ok(plan_tree(&nodes, &edges, down, gap, root_index, &chosen))
    }

    /// Lay `page` out (see `layout_plan`), ONE undo step; returns the number of shapes moved. Nothing is changed (and no undo step made) when
    /// everything is in its place already.
    pub fn layout_apply(&mut self, page: usize, ids: &[String], down: bool, spacing: usize) -> Result<usize, String> {
        let moves = self.layout_plan(page, ids, down, spacing)?;
        self.apply_layout_moves(page, moves)
    }

    /// Lay `page` out as a tree (see `layout_tree_plan`), ONE undo step; returns the number of shapes moved. Nothing is changed
    /// (and no undo step made) when everything is in its place already.
    pub fn layout_tree_apply(&mut self, page: usize, ids: &[String], down: bool, spacing: usize, root: Option<&str>) -> Result<usize, String> {
        self.layout_tree_apply_with(page, ids, down, spacing, root, &[])
    }

    /// `layout_tree_apply` with chosen parents (see `layout_tree_plan_with`).
    pub fn layout_tree_apply_with(&mut self, page: usize, ids: &[String], down: bool, spacing: usize, root: Option<&str>, parents: &[(String, String)]) -> Result<usize, String> {
        let moves = self.layout_tree_plan_with(page, ids, down, spacing, root, parents)?;
        self.apply_layout_moves(page, moves)
    }

    pub(crate) fn apply_layout_moves(&mut self, page: usize, moves: Vec<LayoutMove>) -> Result<usize, String> {
        if moves.is_empty() {
            return Ok(0);
        }
        let depth = self.undo_depth();
        for one in &moves {
            if let Err(error) = self.edit(page, 2, &one.id, one.dx, one.dy, 0.0, 0.0, 0) {
                // leave the drawing as it was
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                return Err(error);
            }
        }
        self.collapse_history(depth);
        Ok(moves.len())
    }
}

