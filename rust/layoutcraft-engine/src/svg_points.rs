//! Connection points in an SVG source (`docs/62-open-stencils.md`): a group with the id `connection-points` holds one `circle` for each point,
//! its centre (`cx`, `cy`, in the SVG's own units) being the point. The group is taken out before the SVG becomes shapes, so it draws nothing in
//! the master; where the SVG has no such group the master keeps the four points in the middles of its sides.

/// The points (centres, in SVG units) and the SVG text without the group.
pub fn split_connection_points(svg: &str) -> (Vec<(f64, f64)>, String) {
    let Ok(document) = roxmltree::Document::parse(svg) else { return (Vec::new(), svg.to_string()) };
    let Some(group) = document.descendants().find(|node| node.is_element() && node.attribute("id") == Some("connection-points")) else { return (Vec::new(), svg.to_string()) };
    let points: Vec<(f64, f64)> = group
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "circle")
        .filter_map(|node| Some((node.attribute("cx")?.trim().parse().ok()?, node.attribute("cy")?.trim().parse().ok()?)))
        .collect();
    let range = group.range();
    (points, format!("{}{}", &svg[..range.start], &svg[range.end..]))
}

/// A point of the SVG as a fraction of the shape's box (`bounds`: left, top, right, bottom in SVG units), from the bottom left as the master's
/// connection rows count. `None` when the box is empty or the point lies more than a hair outside it.
pub fn fraction_of(point: (f64, f64), bounds: (f64, f64, f64, f64)) -> Option<(f64, f64)> {
    let (w, h) = (bounds.2 - bounds.0, bounds.3 - bounds.1);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (fx, fy) = ((point.0 - bounds.0) / w, 1.0 - (point.1 - bounds.1) / h);
    let slack = 0.01;
    ((-slack..=1.0 + slack).contains(&fx) && (-slack..=1.0 + slack).contains(&fy)).then(|| (fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_gives_its_circles_and_leaves_no_trace_in_the_svg() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/><g id="connection-points"><circle cx="5" cy="0" r="1"/><circle cx="10" cy="5" r="1"/></g></svg>"#;
        let (points, rest) = split_connection_points(svg);
        assert_eq!(points, [(5.0, 0.0), (10.0, 5.0)]);
        assert!(!rest.contains("connection-points") && rest.contains("<rect") && roxmltree::Document::parse(&rest).is_ok(), "{rest}");
        let (none, same) = split_connection_points("<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
        assert!(none.is_empty() && same.contains("svg"));
    }

    #[test]
    fn a_point_is_a_fraction_of_the_box_from_the_bottom_left() {
        let bounds = (10.0, 20.0, 110.0, 70.0);
        assert_eq!(fraction_of((60.0, 20.0), bounds), Some((0.5, 1.0)), "the middle of the top edge");
        assert_eq!(fraction_of((10.0, 70.0), bounds), Some((0.0, 0.0)), "the bottom left corner");
        assert_eq!(fraction_of((200.0, 20.0), bounds), None, "far outside");
        assert_eq!(fraction_of((5.0, 5.0), (1.0, 1.0, 1.0, 5.0)), None, "an empty box");
    }
}
