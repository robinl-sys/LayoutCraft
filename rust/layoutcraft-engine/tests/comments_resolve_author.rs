//! Comment resolve and author editing (docs/48-features.md): the resolved flag and edited authors are kept in comments.xml,
//! combined edits are one undo step, and refusals write nothing.
use layoutcraft_engine::Engine;

fn with_comment() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine.page_op(20, 0, 0, "|Me|ME|2026-12-21T03:00:00|Please check").unwrap();
    let list: serde_json::Value = serde_json::from_str(&engine.comments_json().unwrap()).unwrap();
    let id = list[0]["id"].as_str().unwrap().to_string();
    (engine, id)
}

#[test]
fn resolve_and_author_edits_are_stored_and_read_back() {
    let (mut engine, id) = with_comment();
    let find = |engine: &Engine| -> serde_json::Value {
        let list: serde_json::Value = serde_json::from_str(&engine.comments_json().unwrap()).unwrap();
        list.as_array().unwrap().iter().find(|c| c["id"].as_str() == Some(id.as_str())).unwrap().clone()
    };
    assert!(find(&engine).get("resolved").is_none(), "an open comment has no resolved field");
    let depth = engine.undo_depth();
    engine.edit_comment(&id, None, None, Some(true), "2026-12-21T03:01:00").unwrap();
    let entry = find(&engine);
    assert_eq!(entry["resolved"], true);
    assert_eq!(entry["editDate"], "2026-12-21T03:00:00", "resolving does not change the edit date");
    assert_eq!(engine.undo_depth(), depth + 1, "resolving is one undo step");

    // author and text changed together: one undo step
    engine.edit_comment(&id, Some("Checked and done"), Some(("Ada Lovelace", "AL")), Some(false), "2026-12-21T03:02:00").unwrap();
    assert_eq!(engine.undo_depth(), depth + 2, "one undo step for text, author and state together");
    let entry = find(&engine);
    assert_eq!((entry["text"].as_str(), entry["author"].as_str(), entry["initials"].as_str()), (Some("Checked and done"), Some("Ada Lovelace"), Some("AL")));
    assert_eq!(entry["editDate"], "2026-12-21T03:02:00");
    assert!(entry.get("resolved").is_none(), "reopened");

    engine.undo().unwrap();
    let entry = find(&engine);
    assert_eq!((entry["text"].as_str(), entry["author"].as_str()), (Some("Please check"), Some("Me")), "undo restores text and author together");
    assert_eq!(entry["resolved"], true, "the earlier resolved state stays");

    // refusals write nothing and add no undo step
    let before = engine.export().unwrap().to_vec();
    let depth = engine.undo_depth();
    assert!(engine.edit_comment(&id, None, None, None, "2026-12-21T03:03:00").is_err(), "nothing to change is refused");
    assert!(engine.edit_comment("999", None, None, Some(true), "2026-12-21T03:03:00").unwrap_err().contains("no comment"));
    assert!(engine.edit_comment(&id, Some("   "), None, None, "2026-12-21T03:03:00").is_err(), "empty text is refused");
    assert!(engine.edit_comment(&id, None, Some(("", "X")), None, "2026-12-21T03:03:00").is_err(), "an empty author is refused");
    assert!(engine.edit_comment(&id, Some("new text"), None, None, "today").is_err(), "a bad date is refused");
    assert_eq!(engine.undo_depth(), depth);
    assert_eq!(engine.export().unwrap(), before);
}
