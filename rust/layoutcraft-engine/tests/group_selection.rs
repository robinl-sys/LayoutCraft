//! Which shape a click selects in a group: the group first, then the part under the pointer. Runs without the private corpus.
use layoutcraft_engine::Engine;

#[test]
fn a_click_selects_the_group_first_then_the_part_under_the_pointer() {
    let mut engine = Engine::new();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let a = engine.draw(0, 0, 1.0, 1.0, 2.0, 2.0).unwrap();
    let b = engine.draw(0, 0, 3.0, 1.0, 4.0, 2.0).unwrap();
    let alone = engine.draw(0, 0, 6.0, 6.0, 7.0, 7.0).unwrap();
    let group = engine.group_op(0, 0, &format!("{a}\n{b}")).unwrap();
    let target = |engine: &Engine, picked: &str, selected: Option<&str>| engine.click_target(0, picked, selected).unwrap();
    // nothing selected, or another shape: the group
    assert_eq!(target(&engine, &a, None), group);
    assert_eq!(target(&engine, &a, Some(&alone)), group);
    // the group selected: the part under the pointer
    assert_eq!(target(&engine, &a, Some(&group)), a);
    // a part selected: a click on it keeps it, a click on the other part takes that one
    assert_eq!(target(&engine, &a, Some(&a)), a);
    assert_eq!(target(&engine, &b, Some(&a)), b);
    // a shape outside any group is itself
    assert_eq!(target(&engine, &alone, Some(&group)), alone);
    assert!(engine.holds(0, &group, &a) && engine.holds(0, &a, &a));
    assert!(!engine.holds(0, &a, &group) && !engine.holds(0, &group, &alone));
}

