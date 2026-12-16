//! Callouts: a shape attached to a target shape (`docs/45-containers.md`, "Callouts and lists").
//!
//! The tie is two `Relationships` terms and no connector: the callout names its target (`DEPENDSON(6,..)`) and the target lists its
//! callouts (`DEPENDSON(3,..)`). The callout's tail is a control point `Association` that sits on the target's centre, and its user
//! cell `msvSDTargetIntersection` is where the line from the target's centre to the callout's centre leaves the target's box; both are
//! in the callout's own coordinates (origin at its bottom left corner). A target that moves leaves the callout where it is and only
//! the tail follows; deleting the target leaves the callout. A box here is (left, bottom, right, top) in page inches, y up.
use std::collections::BTreeSet;

use crate::containers::{page_membership, parse_relationships};
use crate::writer::RowOverride;

/// The kind of term on a callout that names its target.
pub const CALLOUT_OF: u32 = 6;
/// The kind of term on a target that lists its callouts.
pub const CALLOUTS: u32 = 3;

/// The callouts of a page as (callout, target) sheet IDs, from either end's `Relationships` formula, sorted.
pub fn callout_links(page_xml: &str) -> Vec<(String, String)> {
    let (formulas, _) = page_membership(page_xml);
    let mut links = BTreeSet::new();
    for (id, formula) in &formulas {
        for (kind, named) in parse_relationships(formula) {
            for other in named {
                match kind {
                    CALLOUT_OF => links.insert((id.clone(), other)),
                    CALLOUTS => links.insert((other, id.clone())),
                    _ => false,
                };
            }
        }
    }
    links.into_iter().collect()
}

/// Where the tail of a callout points, in the callout's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tail {
    /// The target's centre: the control point `Association`.
    pub centre: (f64, f64),
    /// Where the line from the target's centre to the callout's centre leaves the target: `msvSDTargetIntersection`.
    pub leaves: (f64, f64),
}

/// The tail of `callout` for `target` (boxes: left, bottom, right, top). `None` for a box with no size.
pub fn tail(callout: (f64, f64, f64, f64), target: (f64, f64, f64, f64)) -> Option<Tail> {
    let (tw, th) = (target.2 - target.0, target.3 - target.1);
    if tw <= 0.0 || th <= 0.0 || callout.2 <= callout.0 || callout.3 <= callout.1 {
        return None;
    }
    let centre = ((target.0 + target.2) / 2.0, (target.1 + target.3) / 2.0);
    let from = ((callout.0 + callout.2) / 2.0, (callout.1 + callout.3) / 2.0);
    let (dx, dy) = (from.0 - centre.0, from.1 - centre.1);
    // how far along the line (1 is the callout's centre) the target's box ends; a callout inside the target ends at its own centre
    let reach = |half: f64, d: f64| if d.abs() < 1e-12 { f64::INFINITY } else { half / d.abs() };
    let along = reach(tw / 2.0, dx).min(reach(th / 2.0, dy)).min(1.0);
    let leaves = if along.is_finite() { (centre.0 + dx * along, centre.1 + dy * along) } else { centre };
    let local = |p: (f64, f64)| (p.0 - callout.0, p.1 - callout.1);
    Some(Tail { centre: local(centre), leaves: local(leaves) })
}

fn number(v: f64) -> String {
    let text = format!("{v:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The rows of a callout instance that carry its tail: the control `Association` (written `Width*k` and `Height*k` the way Visio does, so a
/// later resize of the callout keeps the point on the target's centre) and the user cell `msvSDTargetIntersection`.
pub fn tail_rows(tail: Tail, width: f64, height: f64) -> Vec<RowOverride> {
    let ratio = |value: f64, size: f64, name: &str| if size.abs() > 1e-9 { format!("{name}*{}", number(value / size)) } else { number(value) };
    let point = format!("PNT({},{})", number(tail.leaves.0), number(tail.leaves.1));
    vec![
        RowOverride {
            section: "User".to_string(),
            section_index: String::new(),
            row_index: "msvSDTargetIntersection".to_string(),
            row_type: None,
            cells: vec![("Value".to_string(), point.clone(), point)],
        },
        RowOverride {
            section: "Control".to_string(),
            section_index: String::new(),
            row_index: "Association".to_string(),
            row_type: None,
            cells: vec![
                ("X".to_string(), number(tail.centre.0), ratio(tail.centre.0, width, "Width")),
                ("Y".to_string(), number(tail.centre.1), ratio(tail.centre.1, height, "Height")),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_read_from_either_end() {
        let page = "<PageContents><Shapes>\
            <Shape ID='1'><Cell N='Relationships' V='0' F='SUM(DEPENDSON(3,Sheet.2!SheetRef(),Sheet.3!SheetRef()))'/></Shape>\
            <Shape ID='2'><Cell N='Relationships' V='0' F='SUM(DEPENDSON(6,Sheet.1!SheetRef()))'/></Shape>\
            <Shape ID='3'/>\
            <Shape ID='4'><Cell N='Relationships' V='0' F='SUM(DEPENDSON(6,Sheet.1!SheetRef()))'/></Shape>\
            </Shapes></PageContents>";
        assert_eq!(callout_links(page), [("2".to_string(), "1".to_string()), ("3".to_string(), "1".to_string()), ("4".to_string(), "1".to_string())]);
    }

    /// The numbers Visio gave for a callout dropped on a 1 x 1 in target (measured: the tail points at the target's centre, and leaves the
    /// target's top edge 0.8 in from its left, in the callout's own coordinates).
    #[test]
    fn the_tail_follows_the_measured_callout() {
        let target = (5.0, 5.0, 6.0, 6.0);
        let callout = (5.554, 6.252, 6.539, 6.567);
        let t = tail(callout, target).unwrap();
        assert!((t.centre.0 - -0.054).abs() < 1e-3 && (t.centre.1 - -0.752).abs() < 1e-3, "{t:?}");
        assert!((t.leaves.0 - 0.246).abs() < 1e-3 && (t.leaves.1 - -0.252).abs() < 1e-3, "{t:?}");
        // the callout moved above and left of a target at (7..8, 6..7), as measured: the line leaves the left edge
        let moved = tail((4.554, 7.752, 5.539, 8.067), (7.0, 6.0, 8.0, 7.0)).unwrap();
        assert!((moved.leaves.0 - 2.446).abs() < 1e-3 && (moved.leaves.1 - -0.965).abs() < 1e-3, "{moved:?}");
        assert!(tail(callout, (1.0, 1.0, 1.0, 2.0)).is_none());
    }

    #[test]
    fn the_rows_hold_the_tail_as_ratios_of_the_callout_size() {
        let t = Tail { centre: (-0.054, -0.752), leaves: (0.246, -0.252) };
        let rows = tail_rows(t, 0.984, 0.315);
        let association = rows.iter().find(|row| row.section == "Control").unwrap();
        assert_eq!(association.cells[1].2, format!("Height*{}", number(-0.752 / 0.315)));
        assert!(rows.iter().find(|row| row.section == "User").unwrap().cells[0].2.starts_with("PNT(0.246"));
    }
}
