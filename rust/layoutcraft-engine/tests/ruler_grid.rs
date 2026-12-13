//! A page's Ruler & Grid cells (grid spacing, grid origin, ruler origin) are kept in the file, are one undo step and
//! refuse values out of range. Runs without the private corpus.
use layoutcraft_engine::Engine;

#[test]
fn ruler_and_grid_cells_are_kept_with_the_page() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    engine.page_op(1, 0, 0, "Page-2").unwrap();
    let start = engine.ruler_grid(0).unwrap();
    assert_eq!(start.grid_spacing, (0.0, 0.0), "a new page has a variable grid");
    let depth = engine.undo_depth();
    engine.page_op(42, 0, 0, "0.5|0.25|1|2|3|4").unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    let bytes = engine.export().unwrap().to_vec();
    let mut reopened = Engine::new();
    reopened.open(bytes).unwrap();
    let kept = reopened.ruler_grid(0).unwrap();
    assert_eq!((kept.grid_spacing, kept.grid_origin, kept.ruler_origin), ((0.5, 0.25), (1.0, 2.0), (3.0, 4.0)));
    assert_eq!(reopened.ruler_grid(1).unwrap().grid_spacing, (0.0, 0.0), "the other page keeps its own");
    for bad in ["-1|0|0|0|0|0", "0|0|0|0|1e9|0", "1|2|3", "a|0|0|0|0|0"] {
        assert!(engine.page_op(42, 0, 0, bad).is_err(), "{bad} is refused");
    }
    engine.undo().unwrap();
    assert_eq!(engine.ruler_grid(0).unwrap(), start);
}
