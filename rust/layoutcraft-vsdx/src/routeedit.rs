//! Editing the route of an orthogonal connector by hand (`docs/66-connector-reroute.md`): a segment is moved sideways and the route stays at right
//! angles. Points are page inches; the first and last point are the connector's ends and never move.

/// The room an end segment leaves at its shape before it turns, in inches, when it is moved sideways (a shorter segment leaves half of it).
const STUB: f64 = 0.2;
const EPS: f64 = 1e-6;

/// `route` with segment `segment` (the one from point `segment` to the next) moved by `offset` perpendicular to itself: up (+y) for a horizontal
/// segment, right (+x) for a vertical one. A segment between two corners slides; a segment that starts or ends at an end of the connector gets a
/// short stub at its shape first, so the line still leaves the shape the way it did. An error for a diagonal segment, a segment of a straight
/// two-point route (nothing to slide), or one without length.
pub fn move_segment(route: &[(f64, f64)], segment: usize, offset: f64) -> Result<Vec<(f64, f64)>, String> {
    let n = route.len();
    if n < 2 || segment + 1 >= n {
        return Err("that segment is not part of the route".to_string());
    }
    if n == 2 {
        return Err("a straight connector has no corner to slide; it needs a bend first".to_string());
    }
    let (a, b) = (route[segment], route[segment + 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let horizontal = dy.abs() < EPS && dx.abs() >= EPS;
    let vertical = dx.abs() < EPS && dy.abs() >= EPS;
    if !horizontal && !vertical {
        return Err("only a horizontal or vertical segment can be moved".to_string());
    }
    if offset.abs() < EPS {
        return Ok(route.to_vec());
    }
    let side = |p: (f64, f64)| if horizontal { (p.0, p.1 + offset) } else { (p.0 + offset, p.1) };
    let length = if horizontal { dx.abs() } else { dy.abs() };
    let stub = STUB.min(length / 2.0);
    let along = |from: (f64, f64), toward: (f64, f64)| {
        let (ux, uy) = ((toward.0 - from.0) / length, (toward.1 - from.1) / length);
        (from.0 + ux * stub, from.1 + uy * stub)
    };
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(n + 2);
    for (i, p) in route.iter().enumerate() {
        let touches_begin = segment == 0 && i == 0;
        let touches_end = segment + 1 == n - 1 && i == n - 1;
        if i == segment || i == segment + 1 {
            if touches_begin {
                // the end stays; the line leaves its shape a little way, then turns
                let q = along(*p, b);
                out.extend([*p, q, side(q)]);
                continue;
            }
            if touches_end {
                let q = along(*p, a);
                out.extend([side(q), q, *p]);
                continue;
            }
            out.push(side(*p));
        } else {
            out.push(*p);
        }
    }
    Ok(tidy(out))
}

/// The route without repeated points and without a point in the middle of a straight run.
fn tidy(points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| (q.0 - p.0).abs() < EPS && (q.1 - p.1).abs() < EPS) {
            continue;
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let straight = ((a.0 - b.0).abs() < EPS && (b.0 - p.0).abs() < EPS) || ((a.1 - b.1).abs() < EPS && (b.1 - p.1).abs() < EPS);
            if straight {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn right_angled(route: &[(f64, f64)]) -> bool {
        route.windows(2).all(|w| (w[0].0 - w[1].0).abs() < EPS || (w[0].1 - w[1].1).abs() < EPS)
    }

    #[test]
    fn a_segment_between_two_corners_slides() {
        // a Z: right, down, right
        let route = [(0.0, 4.0), (2.0, 4.0), (2.0, 1.0), (5.0, 1.0)];
        let moved = move_segment(&route, 1, 1.5).unwrap();
        assert_eq!(moved, [(0.0, 4.0), (3.5, 4.0), (3.5, 1.0), (5.0, 1.0)]);
        assert!(right_angled(&moved) && moved.first() == route.first() && moved.last() == route.last());
    }

    #[test]
    fn an_end_segment_leaves_its_shape_first_and_the_ends_never_move() {
        // an L: down from the begin, then right to the end
        let route = [(1.0, 5.0), (1.0, 2.5), (5.0, 2.5)];
        let moved = move_segment(&route, 0, 0.8).unwrap();
        assert!(right_angled(&moved), "{moved:?}");
        assert_eq!(moved.first(), route.first());
        assert_eq!(moved.last(), route.last());
        assert!(moved.len() > route.len(), "a stub and a corner were added: {moved:?}");
        // the first leg still goes down from the begin, the line then runs 0.8 in to the right
        assert!(moved[1].0 == 1.0 && moved[1].1 < 5.0 && moved[2].0 > 1.0, "{moved:?}");
        // the last segment, from the other end
        let other = move_segment(&route, 1, -0.5).unwrap();
        assert!(right_angled(&other) && other.last() == route.last(), "{other:?}");
    }

    #[test]
    fn what_cannot_be_moved_says_so() {
        assert!(move_segment(&[(0.0, 0.0), (3.0, 0.0)], 0, 1.0).unwrap_err().contains("bend"));
        assert!(move_segment(&[(0.0, 0.0), (3.0, 1.0), (3.0, 4.0)], 0, 1.0).unwrap_err().contains("horizontal or vertical"));
        assert!(move_segment(&[(0.0, 0.0), (3.0, 0.0), (3.0, 4.0)], 5, 1.0).is_err());
        let same = [(0.0, 0.0), (3.0, 0.0), (3.0, 4.0)];
        assert_eq!(move_segment(&same, 1, 0.0).unwrap(), same);
    }
}
